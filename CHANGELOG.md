# Changelog

This file records the history of FrankenWaste for agents and people who need to know what exists, when it landed,
why it changed and where the evidence lives.

## Scope and method

- **Scope window:** from the owner's deep-research prompt (2026-11-25) through implementation on main.
- **Sources, in order of trust:**
  1. the plan's own change log and method table, plan §0.2 and §0.5
     ([`COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`](COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md));
  2. the review files in [`planning/reviews/`](planning/reviews/) and the Brenner record in
     [`planning/brenner/`](planning/brenner/);
  3. the bead graph in [`.beads/issues.jsonl`](.beads/issues.jsonl);
  4. file modification times of the planning artifacts, in US Eastern time (EST). The bead-review files carry the
     UTC date, 2026-12-01, because they were written after 19:00 EST.
- **No git history before the first commit.** The whole planning record was imported in one commit
  ([`93efa99`](https://github.com/Dicklesworthstone/franken_waste_management/commit/93efa99c8476b864c12265b27ff4f078813a2590)),
  so each entry cites the artifact that carries the change, not a commit.
- **No tags or GitHub Releases exist as of 2026-12-18.** Version numbers below refer to the plan document.

## Version Timeline

| Version | Date | Kind | Summary |
|---|---|---|---|
| Unreleased | 2027-01-02 UTC | BD-024 · [Drivers, billing reviews and savings](README.md#inspect-the-active-known-answers) | KA-WST-84, 85 and 90 have fixtures and runners, so 75 of the 80 M1 cases do. Each shift gets its own qualified driver or the shifts that cannot be covered are named, and a headcount is refused where a qualification is needed. A billing review is scored net of credits, without disputed amounts, and only if it looked both ways. Two decisions cannot claim one route removal. Appendix K gives these as rules without amounts, so the fixtures' amounts are made up. |
| Unreleased | 2027-01-02 UTC | BD-024 · [Nineteen more worked examples run](README.md#inspect-the-active-known-answers) | KA-WST-09 to 13, 31, 35, 36, 39, 46 to 48, 51 to 53, 57, 67, 68 and 75 have fixtures and runners, so 72 of the 80 M1 cases do: landfill gas and the plant to build for it, leachate, liner head, truck life, billing review, price rises and the accounts they lose, a recycling plant's balance, airspace uses, index drift, the two covenant bases, test power and stale figures. A test changes each of their 120 inputs and requires another answer. The plan prints no costs for 51 and 52; the ones used were solved from 51 and give all of 52. KA-WST-30 is left out because its printed $3.5149/h does not follow from its inputs ($3.5110/h does). |
| Unreleased | 2027-01-02 UTC | Website · [Put the photograph on a new square as soon as it is read](docs/website-twins.md#twin-by-twin) | Storm and the Lidar twin stood a newly picked landfill's ground bare until every tree in its photograph was planted and drawn from far off, about 7 s in a preview under load. `dress` (`web/src/models/ground.ts`) now lays the photograph and its cover as soon as it is read; the trees and the shade under them have their own fade, which starts once they are planted. |
| Unreleased | 2027-01-02 UTC | Website · [The Lidar twin at every traced landfill flown twice](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The Lidar twin showed Juniper Ridge alone. It now takes any of the 1,062 traced landfills whose gain between two USGS lidar surveys the extract records, picked in its own search box or in another twin. `web/src/flights.ts` draws the two surveys again, refuses any that do not give the recorded gain, levels the later onto the earlier and writes `web/aerial/<id>.flights`; on the footprint the files stand at most 4 m³ from the gain. Aerial edition 5 adds them. |
| Unreleased | 2027-01-02 UTC | Website · [Keep the twin in use still when a pick changes the twins above it](docs/website-twins.md#twin-by-twin) | A landfill picked in one twin is taken by all of them, and their text changes length with it: picking Union Parish in the Lidar twin grew Storm by 18.5 px on a wide screen, and on a phone moved the twins above by 18.5, 37.1 and -34.4 px. Chrome kept the Lidar twin still; WebKit moved it by all of it. `web/src/client/anchor.ts` scrolls by such a move where the browser has not, and the smoke job "a landfill picked in one twin leaves that twin where it was, in Chrome and in WebKit" checks it (`web/src/smoke.ts`). |
| Unreleased | 2027-01-02 UTC | Website · [Start each scene without a ResizeObserver error](docs/website-twins.md#twin-by-twin) | Each scene's label observer began watching the panels, the hint and the scene's buttons from inside its own first report, so their first reports waited a frame and the browser fired "ResizeObserver loop completed with undelivered notifications" on the page, six times on the home page in Chrome and in WebKit. What it meets inside a report is now watched from the next frame, which reports at the same time (`web/src/figures/stage.ts`). |
| Unreleased | 2027-01-02 UTC | Website · [Keep Storm's and the Machine's timelines one width as they play](docs/website-twins.md#twin-by-twin) | A day of 10 mm of rain or more, or 10 gal/h of diesel or more, widened the timeline's header by a character, so the timeline narrowed by 7.75 or 9.28 px and was drawn again, and widened back the next moment. Each header now has a fixed width on a wide screen and each figure room for its widest value (`web/static/stage.css`). |
| Unreleased | 2027-01-02 UTC | [One checkout, no worktrees](AGENTS.md#safety) | Work happens on `main` in the one checkout, mirrored to `master`. Worktrees, second clones and staging copies are ruled out for any reason: about 250 staging clones had held 104 finished changes that never reached `main`. |
| Unreleased | 2027-01-02 UTC | BD-031, BD-014 · [Count the verbs that really work](tests/e2e/gate-surf-01/census.sh) | The census runs the CLI suite on the real binary and counts, per milestone, the verbs that are registered, built, worked and refused. Help, previews and usage errors do not count as work, and a built verb without one successful call fails it. All 59 built verbs pass, and all 193 later ones refuse. The suite now also denies every registered verb once. |
| Unreleased | 2027-01-02 UTC | BD-233 · [Challenge a cap decision with reordered rows](README.md#check-a-market-after-a-cap-miss) | `f3_review.py compare` takes an archived review and a second mirror run on the same rows in another order, and refuses unless everything but the two file digests is equal. Five synthetic releases with independent answers check it (`tests/e2e/bd-233`). `fwaste-gaterun` does not offer the exercise yet, and the held-out pilot has not been compared. |
| Unreleased | 2027-01-02 UTC | BD-240 · [Recognize the January 1 site release](crates/fwaste-verify/src/e2e/scenarios/site.rs) | The offline replay knows the site release of January 1 with its photos, federal files and counts: 4,330 landfills, 9,767 photo, ground and tree files and 7,181 links. It had stopped at December 27 and would have refused a correct build. Earlier releases still replay, and a mix of two is refused. |
| Unreleased | 2027-01-02 UTC | BD-023, BD-205 · [Bring the CLI tests up to the step reader](crates/fwaste-cli/tests/support/capture.rs) | The step reader refuses a log without its last line feed, and the CLI tests built theirs without one, so their replays failed and their expected refusals passed for the wrong reason. They now write the log as the harness does, and check that an absent file exits 5 with FWASTE-REF-253 while a wrong pin exits 8 with FWASTE-REF-530. Three tests of `fwaste-verify` that failed on the series pass again. |
| Unreleased | 2027-01-02 UTC | BD-024 · [Fifteen more worked examples run](README.md#inspect-the-active-known-answers) | KA-WST-07, 08, 16, 17, 19, 20, 21, 25, 69 to 74 and 83 have fixtures, runners and locked digests: survey error and density, settlement, cover savings, remaining life, the closure tail, fleet spares, route removal and the gym's statistics. A flow screen never admits a route removal (ADR-ROUTE-02). 53 of the 80 M1 cases have runners. |
| Unreleased | 2027-01-02 UTC | BD-008 · [Check the plan against itself](crates/fwaste-verify/src/plan/integrity.rs) | The plan check now reports an Appendix K case with a repeated row or revision, a formula defined twice in Appendix D, and a §57 task that depends on itself, on a cycle or on a later milestone. |
| Unreleased | 2027-01-02 UTC | BD-020 · [Open a sealed world](README.md#open-a-sealed-world) | `fwaste-sealer` opens a synthetic world, keeps its true masses sealed and publishes only intervals drawn from them. Every published interval holds the truth it describes, rounding included. Opening a name that already holds other truth is refused, and an interrupted opening can resume. |
| Unreleased | 2027-01-01 UTC | BD-233 · [Reopen a market decision](README.md#check-a-market-after-a-cap-miss) | Verify the actual mirror input and both cap outcomes against a witnessed roster and a dated state release. Recompute the 200 draws and output restrictions before checking an archived review by its external digest. Return a typed refusal for a withdrawn ranking. |
| Unreleased | 2027-01-01 UTC | BD-047 · BD-233 · [Compare F3 triggers](README.md#compare-the-two-cap-policies) | Evaluate the same markets under the registered trigger and the narrower sensitivity. Require identical evidence apart from the outcome. Look up each market in the checked fallback before returning supported outputs. |
| Unreleased | 2027-01-01 UTC | BD-231 · BD-232 · [Check the Texas choices](README.md#replay-the-texas-review) | Run the comparison and independent checker on the tracked join. Bind the source, the 19 replies and the prerequisite records. Reject missing reviews, skipped triples, a forged cover, stale stress choices and timeouts. |
| Unreleased | 2027-01-01 UTC | BD-140a · [Review an isolated state release](README.md#run-the-isolated-state-check) | Select an approved Michigan transcription, rights and observation in the runner home. Check the table, reversed order, changed projection, early and stale cuts, and recovery through the installed mirror. Bind the observation before signing and on offline replay. Keep facility rows out of the record. |
| Unreleased | 2027-01-01 UTC | BD-140a · [Refuse backdated survey releases](README.md#check-the-dated-state-table) | Check publication and knowledge time before reading a state file. Reject a shifted Michigan release date or fiscal year. Include the supplied knowledge time on a refusal and keep missing private paths out of the response. |
| Unreleased | 2027-01-01 UTC | BD-228 · [Run both regional reviews](README.md#check-the-installed-regional-review) | Compare 27 archived results with independent predictions for Michigan and North Carolina. Check all 17 refusals, both recoveries and the installed mirror. Require the original score, calibration, rights and state bench before closure. |
| Unreleased | 2027-01-01 UTC | BD-228 · [Reopen a regional decision](README.md#replay-the-regional-decision) | Recalculate the mirror reply, 190 pair decisions, 200 draws, exact bounds, risk thresholds and the publishing-state fallback. Keep the original unknowns and empty reasons visible. Check a prior report offline against those inputs and the separate archive pins. |
| Unreleased | 2027-01-01 UTC | BD-228 · [Join the independently dated release](README.md#join-the-state-ranks) | Check the original receipt and its trusted cut before opening the labels. Match 20 exact IDs. Reject late permission, shared source lineage and swapped ranks even if the resulting scores would agree. |
| Unreleased | 2027-01-01 UTC | BD-228 · [Freeze the regional predictions](README.md#freeze-the-regional-predictions) | Select the top 20 markets by exact tons before admitting ranks. Bind the source cells, geometry, intervals, typed empties, unmatched IDs and draw schedule independently of input order. Keep the local request separate from its witness. |
| Unreleased | 2027-01-01 UTC | BD-230 · [Count every draw within the original budgets](README.md#replay-the-exact-bootstrap-diagnostic) | Group equal insertion choices, keep every occupied state in the count and verify each histogram against a separate enumeration. Check the limit between the two endpoints of a pair, even when their combined table is smaller. |
| Unreleased | 2027-01-01 UTC | BD-140a · [Check both state adapters](README.md#check-the-dated-state-table) | Expose Michigan Table 4 and North Carolina survey inputs in the mirror. Check all 14 synthetic responses including a changed projection and a stale permit. Compare an isolated FY2025 transcription and mirror reply against independently reviewed cells. |
| Unreleased | 2027-01-01 UTC | BD-140a · [Read Michigan Table 4](README.md#read-one-year-of-holdout-data) | Read remaining and used cubic yards separately from the facility and EGLE projections. Check both printed totals and EGLE rounding. Track input bytes and sorted cells separately. Reject malformed quoting in holdout CSVs. |
| Unreleased | 2027-01-01 UTC | BD-140a · [One visible fiscal year per capacity table](README.md#read-one-year-of-holdout-data) | Select the latest visible year and one revision per permit. Reject conflicting timestamps, stale members, duplicate headers, misplaced currency signs and broken numeric grouping. Keep fractional quantities and separate posted fees from capacity. |
| Unreleased | 2027-01-01 UTC | BD-229 · [Replay the installed market comparison](README.md#replay-the-installed-market-comparison) | Check 58,000 triples across five synthetic families. Refuse a changed count even if neither bound moves. Require the 293 responses in order and a verified roster run. Name missing public steps without disclosing private commands. |
| Unreleased | 2027-01-01 UTC | BD-229 · [Compare every resampled market pair](README.md#check-the-market-draws) | Compare the original copy loop and a cached market table for the same 200 draws. Keep the first divergence and the 250 ms budget visible. Use the direct decision until the native benchmark supports a change. |
| Unreleased | 2027-01-01 UTC | BD-043 · [Follow a printed name back to its source](docs/state-records.md#check-the-57-california-ownership-comparisons) | Require the selected admission’s cited roles for every matching site. Check spellings, dates, grades, source rows and omitted capacity records against the retained releases. |
| Unreleased | 2027-01-01 UTC | BD-046 · [Look up a printed reporting parent](docs/state-records.md#check-the-57-california-ownership-comparisons) | Accept fractional and blank shares without stripping malformed suffixes. Keep visually similar digits distinct in the independent reader. Verify refusal and recovery in the CLI. |
| Unreleased | 2027-01-01 UTC | BD-230 · Group equal error rates exactly | Compare integer numerators on a common denominator, reduce the final quantile and count only mass strictly above five percent. Keep draws with no distinct pair at zero. |
| Unreleased | 2027-01-01 UTC | BD-230 · Reuse the counts for placing the next market | Calculate the available slots and their weights once per draw length. Keep zero-copy choices and open endpoints in the state budget. Check all 231 placements for two markets in 20 slots. |
| Unreleased | 2027-01-01 UTC | BD-230 · [Count repeated market pairs](README.md#replay-the-exact-bootstrap-diagnostic) | Count the free slots and possible labelings as each matched pair is placed. Keep the separate occupancy check, every exact count and the original limits. |
| Unreleased | 2027-01-01 UTC | BD-227 · [Check each submitted roster](README.md#replay-the-installed-f3-mirror) | Check the ordered bytes of all 254 mirror requests before emitting a successful replay. A repeated valid roster can have the same answer as a missing permutation. |
| Unreleased | 2027-01-01 UTC | BD-240 · Keep the storm slider under the pointer | Reserve room for the date, rain and tank level on desktop. Check the actual slider position and width with a dry day and a full tank. |
| Unreleased | 2027-01-01 UTC | BD-227 · [Replay the installed F3 mirror](README.md#replay-the-installed-f3-mirror) | Bind the installed executable, all 226 orderings and both directions of ten boundaries to the reviewed run. Check seven invalid rosters, the altered bound and recovery in the original captures and signed log. Keep the synthetic exercise independent of archive access and field qualification. |
| Unreleased | 2027-01-01 UTC | BD-230 · [Run the bootstrap check in isolation](README.md#replay-the-exact-bootstrap-diagnostic) | Reproduce both graphs from the declared files alone. Check the response bytes against the general command and verify a signed run from a checkout containing just the approved inputs and the lockfile. |
| Unreleased | 2027-01-01 UTC | BD-033 · BD-038 · Exercise missing and substituted site data | Compare authorized previews with reads before and after a wrong file arrives. Verify state-only changes leave the federal export identical and repeated activity rows prevent publication even with a fresh pin. |
| Unreleased | 2027-01-01 UTC | BD-240 · Keep the paused wheel track still | Reserve space for two diesel digits on the desktop compactor. Check the initial gauge before scripts run so a change through 10 gal/h cannot resize the track. |
| Unreleased | 2027-01-01 UTC | BD-230 · Verify the exact bootstrap exercise | Compare the two reversal graphs by counting market blocks in Rust. Reconstruct both diagnostic replies and the intervening refusal before crediting the signed log. Leave the 200-draw decision alone. |
| Unreleased | 2027-01-01 UTC | BD-227 · BD-230 · Verify the requested tail | Refuse an unavailable exact calculation even when its notice matches the supplied digest. Keep the 200 draws, outcome and fallback available for separate review. |
| Unreleased | 2027-01-01 UTC | BD-201 · Compare an installed M0 candidate | Check 22 approved exits with both installed readers. Replay the reviewed command, withdraw an early exit, replace an approval and expire a signer. Retain a private, independently readable log. |
| Unreleased | 2027-01-01 UTC | BD-152 · Preserve the upstream filing | Check the archived body and dated header together. Reject a rewritten reference even with a matching inline digest. Keep the original WM-03 discrepancy visible. |
| Unreleased | 2027-01-01 UTC | BD-023 · BD-022 · Check signed scenario logs before counting a pass | Inspect the authenticated bytes once for record, status and closure checks. Reject incomplete E2E passes even without a plan pin. Keep failed attempts available for diagnosis. |
| Unreleased | 2027-01-01 UTC | BD-023 · BD-201 · [Find the first missing step](README.md#inspect-saved-steps-offline) | Require the last line feed and a local capture directory. Identify the expected exit and refusal at a displaced step without repeating text from the log. |
| Unreleased | 2027-01-01 UTC | BD-204 · BD-038 · Keep export diagnostics private | Withhold the requested reporter on an unrelated destination. Compare direct and preview replies across sites and identify the failing operation without repeating the private note. |
| Unreleased | 2027-01-01 UTC | BD-205 · BD-014 · [Locate a missing custody reversal](README.md#repeat-the-installed-demonstration) | Check a two-entry ledger against the three verified receipts before and after the reversal. Independently derive the printed read pin and compare the recovered key and root. |
| Unreleased | 2027-01-01 UTC | BD-014 · BD-015 · [Find where two journals first disagree](README.md#find-where-two-journals-first-disagree) | Replace the incomplete replay command with a pinned diagnostic. Report the last shared root and first unmatched entry on each side, even within the same second. |
| Unreleased | 2027-01-01 UTC | BD-205 · [Check local imports](README.md#try-the-installed-cli-from-any-directory) | Require regular files for the transferred profile and local grant. Reject a linked receipt root before reading its contents. Keep ordinary quote reads compatible with existing paths. |
| Unreleased | 2027-01-01 UTC | BD-028 · BD-008 · [Reserve required scenario names](README.md#check-a-registered-step-sequence) | Withhold execution and passing credit when a required integration command lacks a reviewed inventory. Keep failed attempts available to the history reader. |
| Unreleased | 2027-01-01 UTC | BD-205 · [Repeat the synthetic handoff](README.md#repeat-the-installed-demonstration) | Exercise the installed pilot, quote, receipt export and gate inventory on clean and retained imports under two Linux locales. Check the original outputs offline and report the remaining approval gaps. |
| Unreleased | 2027-01-01 UTC | BD-039 · BD-205 · [Recover missing pilot inputs](README.md#try-the-installed-cli-from-any-directory) | Distinguish absent network and survey files from failed verification on five route and market commands and two airspace reads. |
| Unreleased | 2027-01-01 UTC | BD-023 · BD-205 · [Check private step captures](README.md#inspect-saved-steps-offline) | Expose the ordered scenario check in the installed verifier. Allow a separate log digest for envelope diagnostics and report which checks ran. |
| Unreleased | 2027-01-01 UTC | BD-205 · BD-038 · [Distinguish missing site inputs](README.md#try-the-installed-cli-from-any-directory) | Identify an absent federal index or state release and retain the original pin. Keep damaged files, linked inputs and changed bytes on the verification path. |
| Unreleased | 2027-01-01 UTC | BD-205 · BD-203 · [Reopen an offer on another machine](README.md#reopen-the-quote-on-another-machine) | Bind the original profile bytes, annual basis, time and caller to a printed read. Recheck authority and recompute the pin in the offline price readers. |
| Unreleased | 2027-01-01 UTC | BD-205 · BD-014 · [Verify a delivered receipt directory](README.md#follow-a-milestone-refusal) | Print a path-free check with the digest of the exact manifest. Verify every committed receipt and reject additional files, missing rows and substitutions. |
| Unreleased | 2027-01-01 UTC | BD-014 · BD-016 · [Reopen a reviewed report](README.md#follow-a-milestone-refusal) | Carry the resolved ledger, cutoff and caller into the printed action. Reauthorize and compare the answer before returning it. |
| Unreleased | 2027-01-01 UTC | BD-018 · BD-202 · [Verify a historical replay](README.md#replay-a-calibration-at-a-historical-cut) | Check each payload and forecast sample within the cut. Continue checking the chain beyond it without reading later payloads into the historical answer. |
| Unreleased | 2027-01-01 UTC | BD-015 · BD-202 · Read one committed effect | Return the receipt and its exact journal row from one authorized scan. Check the rest of the chain and keep equal payloads on different effects distinct. |
| Unreleased | 2027-01-01 UTC | BD-022 · [Follow reopened prerequisites](README.md#check-the-approved-runs-for-a-set-of-tasks) | Propagate a missing, open, cyclic or unsupported dependency through the closed tasks and their epics. Retain the independent checks for reviewed commands. |
| Unreleased | 2027-01-01 UTC | BD-201 · BD-022 · [Select milestone exit records](README.md#check-a-milestone-against-your-selection) | Check one saved candidate reply per due gate against the signed history. Show missing, extra, superseded and mixed-build results on both command surfaces. |
| Unreleased | 2027-01-01 UTC | BD-204 · BD-038 · [Local export replay](docs/state-records.md#replay-both-state-decisions) | Verify private previews, redacted bytes, refusals, unchanged notes and stale retries under two local simulation grants. Keep the export check opt-in. |
| Unreleased | 2027-01-01 UTC | BD-204 · [Paired site replay](docs/state-records.md#replay-both-state-decisions) | Follow the installed commands for both states and compare their answers to the original releases. Check each admission boundary, omitted record and shared allocation. |
| Unreleased | 2027-01-01 UTC | BD-204 · [Capacity requirements](docs/state-records.md#test-a-capacity-requirement) | Test a whole number of short tons against unrounded bounds on both sides of a revision. Keep the requirement on follow-ups and evaluate it separately in each permit assignment. |
| Unreleased | 2027-01-01 UTC | BD-204 · BD-038 · [Refused points](docs/state-records.md#ask-about-a-site) | Refuse a point when a site lacks a comparable state figure. Carry the age limit, design band and selected inputs into the suggested lookup. |
| Unreleased | 2027-01-01 UTC | BD-204 · [Shared Texas permits](docs/state-records.md#ask-about-a-site) | Follow each disputed permit to its possible recipients at the cut. Show joint assignments and individual bounds without adding a shared permit to the benchmark. |
| Unreleased | 2027-01-01 UTC | BD-204 · BD-043 · [State members](docs/state-records.md#ask-about-a-site) | Keep the excluded activity and permit rows alongside the figures used in the set. Each omission retains its reason and citation. |
| Unreleased | 2027-01-01 UTC | BD-038 · BD-033 · [Export a private card](docs/state-records.md#export-a-card) | Keep filenames literal across reads, omit them from failed export diagnostics, and refuse cards too large to reopen. On Unix, restrict the file before writing the first byte. |
| Unreleased | 2027-01-01 UTC | BD-046 · [Reopen the California comparison](docs/state-records.md#check-the-57-california-ownership-comparisons) | Check the installed owner reader against the captured roles at each admission. Account for the mixed-date site and separate broad category agreements from name evidence. |
| Unreleased | 2027-01-01 UTC | BD-204 · BD-032 · [Find the dated card](docs/state-records.md#ask-about-a-site) | Carry the checked state file and its pin from search to the selected listing. The installed tour opens the same filing by either route and rechecks the grant. |
| Unreleased | 2027-01-01 UTC | BD-046 · [Read dated roles](docs/state-records.md#ask-about-a-site) | Separate reporting parents, operators and owners. Trace name and brand clues to the cited rows and distinguish an announced start from an earlier filing. |
| Unreleased | 2026-12-31 UTC | BD-200 · BD-028 · [Verify the outage drill](README.md#verify-the-december-outage-drill) | Recompute ten responses from the two public archives. Bind the approved mirror and retained inputs, check the five refusals and require separate proof of weekly coverage. |
| Unreleased | 2026-12-31 UTC | BD-200 · BD-002 · [Restore two observations](README.md#restore-two-observations-of-the-same-url) | Keep the first release readable through a partial import. Check every restored count and tie each native read to the cited capture, even when two releases have identical bodies. |
| Unreleased | 2026-12-31 UTC | BD-037 · BD-038 · [Check the returned steps](tests/e2e/test_step_log.py) | Run the source, pilot, forecast and calibration checks on Python 3.9 as well. Require all original responses in order and verify every digest before writing any capture. |
| Unreleased | 2026-12-31 UTC | BD-039 · [Check all seven diagnostic commands](docs/haul-paths.md#check-it) | Recalculate the airspace, road and catchment results with exact fractions. Check the original bytes and commands for all 263 steps on the worker, on return and in the offline verifier. |
| Unreleased | 2026-12-31 UTC | BD-039 · [Honor recorded haul capacity](docs/haul-paths.md) | Keep a path with zero daily capacity out of delivered prices and competing offers. Show all reasons it stopped, retain loaded drive time and compare like services at each origin. |
| Unreleased | 2026-12-31 UTC | BD-037 · [Verify the catalog handoff](crates/fwaste-verify/src/e2e/scenarios/source.rs) | Bind all 30 commands to the original response bytes. Recompute the six snapshots, export receipt, page selection and rights decisions in the offline verifier. |
| Unreleased | 2026-12-31 UTC | BD-037 · [Read the mirror's two files](tests/e2e/bd-037/run.sh) | Pass the synthetic export between the two workspaces. Check the exact files, both clocks, quarantine, last successful read and isolation. Give callers a remedy they can use after an outage or a stale release. |
| Unreleased | 2026-12-31 UTC | BD-037 · BD-003 · [Check the terms of each release](README.md#inspect-a-mirror-publication-offline) | Share the M0 rights table between the mirror and the reader. Reject altered terms on any registered release even when the catalog, rights file and operator pin agree with each other. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Verify both sides of a dispute](tests/e2e/bd-038/twin.py) | Recompute each pilot range from the two dated filings. Reject changed federal or state endpoints, survey dates and design margins even when a copied gap still agrees. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Preserve reported precision](docs/state-records.md#compare-two-assignments-for-a-tied-reporter) | Keep a reviewed site's annual disposal at the precision of the original filing, including a reported zero. Use the cohort's decimal places only when computing totals. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Replay the installed twin](docs/state-records.md#replay-the-installed-twin) | Follow one disputed site through a dated investigation, all three assignments, interrupted redacted export and one local forecast after a lost reply. The offline reader checks the original responses and the forecast journal before retry. |
| Unreleased | 2026-12-31 UTC | BD-038 · BD-033 · [Compare a tied site assignment](docs/state-records.md#compare-two-assignments-for-a-tied-reporter) | Preview and save a conditional choice for one reporter under a Sim mandate. Reopen the exact choice against the original index and show how it changes the range while retaining the source evidence. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Count disposal once per reporter](docs/state-records.md#check-the-links) | Bound RY2023 disposal tied to LMOP listings. Group competing links by federal reporter, show the tonnage awaiting review and list missing filings separately. |
| Unreleased | 2026-12-31 UTC | BD-038 · BD-033 · [Write a reviewed card](docs/state-records.md#export-a-card) | Carry the destination digest or absence from a preview into its executable command. Require a fresh review if another valid export arrived in the meantime. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Preserve an existing card](docs/state-records.md#export-a-card) | Before replacing a local file, reproduce the complete earlier card from the pinned inputs at its recorded date. Preserve annotated, unrecognized and newer files. |
| Unreleased | 2026-12-31 UTC | BD-038 · [Compare like quantities](docs/state-records.md#see-how-the-two-sources-agree-overall) | Refuse a statewide benchmark that would mix ratios and densities. An empty sample reports its exclusions without assigning a unit or quartiles. |
| Unreleased | 2026-12-31 UTC | BD-038 · BD-043 · [Read a state cohort at a cut](docs/state-records.md#find-the-disagreements) | Limit source notices to the cards in force at the requested time and in the requested state. Reconcile each benchmark plan with the independently joined sites, including every reason for leaving one out. |
| Unreleased | 2026-12-31 UTC | BD-202 · BD-016 · [Recheck forecast recovery](crates/fwaste-cli/tests/recover_forecast.rs) | Check the recorded step names before looking up private replies. Exercise a renamed step and a duplicate, then replay both original histories after all substitutions. |
| Unreleased | 2026-12-31 UTC | BD-043 · BD-204 · [Find what changed at each release](docs/state-records.md#find-what-changed-at-each-release) | Separate corrected filings from reordered rows and show when a California comparison changes. Reopen each dated card with the installed CLI and reject a missing observation or altered citation before replay. |
| Unreleased | 2026-12-31 UTC | BD-204 · BD-040 · [Check a site against later registry releases](README.md#check-a-site-against-later-registry-releases) | Follow a reporter across pinned ECHO downloads from the archive or mirror baseline. Show which exact local links changed and which lookups opened or cleared while preserving the original site card. |
| Unreleased | 2026-12-31 UTC | BD-002 · BD-040 · [Find the first registry change across releases](README.md#find-the-first-registry-change-across-releases) | Show E-GGRT reassignments between successive ECHO observations, including returns to the original ID. Check each changed California pair against each requested SWIS release and preserve both dates. |
| Unreleased | 2026-12-31 UTC | BD-014 · BD-016 · BD-018 · [Review a calibration](README.md#replay-a-calibration-at-a-historical-cut) | Check the observations, monitor and selected journal prefix during each evidence preview. Pin the inputs in the suggested read and refuse changes between review and use. |
| Unreleased | 2026-12-31 UTC | BD-005 · BD-043 · [Check the California activity export](README.md#check-the-california-activity-export) | Split the joined ZIP and reporting agency fields at the named boundary. Refuse ambiguous columns before reading capacity. Compare the native adapter with each isolated source release and keep state rows private. |
| Unreleased | 2026-12-31 UTC | BD-002 · [Capture a later release](README.md#capture-a-later-release-and-reopen-both-dates) | Keep the retrieval day of each response when a download crosses midnight. Publish the batch at one cut. Check the saved bytes before reporting a successful capture and identify short HTTP responses for a fresh collection. |
| Unreleased | 2026-12-30 UTC | BD-004 · [Read a multi-page release](README.md#read-a-multi-page-release) | Prevent a successful page from hiding a failed, quarantined, expired or stale sibling. Classify HTTP errors before storing a response. Compare the mirror and the agent at the failure and recovery cuts. Recompute the prefix, tasks, release permissions and catalog digests from the original pages. |
| Unreleased | 2026-12-30 UTC | BD-028 · [Select a gate run in advance](README.md#select-a-gate-run-in-advance) | Check the requested gate arm before launch and report the approved row. Keep the M0 rights and M1 identity checks separate in the closure audit. |
| Unreleased | 2026-12-30 UTC | BD-003 · [Check a release before use](README.md#check-a-release-before-use) | Match a grant to its source before use, store lint and publication. Refuse conflicting registrations. Verify the cut before and after a crossed grant, the two Overture routes and recovery from a denied export. Reject altered decisions even with new digests. |
| Unreleased | 2026-12-30 UTC | BD-022 · [Prove the public import before calibration](README.md#prove-the-public-import-before-calibration) | Bind the selected mirror executable and 18 public files. Check the admitted release, two native readbacks and three failed imports. Require the original capture and mirror records in the forecast audit. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Check the installed mirror](README.md#reconcile-a-native-mirror-with-the-public-capture) | Check canonical responses before printing a status. Emit dotted verbs, UTC clocks, typed results and usable next actions. Reconcile the new reports with the original snapshots, field checkpoint, work queue and unchanged F3 example. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Reconcile a native mirror](README.md#reconcile-a-native-mirror-with-the-public-capture) | Replay all nine public archives in a fresh store using the retained day-one files. Separate the import and recovery check from later site analyses. Keep the detailed step log private. |
| Unreleased | 2026-12-30 UTC | BD-022 · [Replay a calibration at a historical cut](README.md#replay-a-calibration-at-a-historical-cut) | Reconstruct ticket history, forecast evidence and outward mean bounds from the registered M0 inputs. Require that run for forecast recovery and keep the M1 exit separate. |
| Unreleased | 2026-12-30 UTC | BD-028 · [Replay the day-one capture offline](README.md#replay-the-day-one-capture-offline) | Read retained WARC and CDX pairs outside the clean checkout. Check both manifests and every selected file before launch and again before signing. Keep the stored report independent of the backup location. |
| Unreleased | 2026-12-30 UTC | BD-028 · [Select a gate run in advance](README.md#select-a-gate-run-in-advance) | Inspect the dependency lock for each workspace in the plan. Refuse a missing lock or a run that changes tracked source, the index, or any of those locks. |
| Unreleased | 2026-12-30 UTC | BD-018 · [Replay a calibration at a historical cut](README.md#replay-a-calibration-at-a-historical-cut) | Bind the journal, forecast view and admitted revisions to one cut. Reject backdating and windows that share an observation. Check the full ledger and CLI exercise, including triage follow-ups. Report the bounds with their units, evidence and knowledge state. |
| Unreleased | 2026-12-30 UTC | BD-202 · [Replay a lost acknowledgement and a later correction](README.md#compare-forecasts-across-releases) | Race two retries on a real Sim journal. Verify the original claim, both release cuts, live authorization and the evidence for a matched or withheld comparison. Require distinct occurrences throughout. |
| Unreleased | 2026-12-30 UTC | BD-202 · [Recover a committed forecast after a lost reply](README.md#register-and-check-a-sample-forecast) | Use the committed journal prefix to recover an exact registration or resolution without replacing the active writer. Check retained data, preserve the first witness and withhold the original digest on a conflict. |
| Unreleased | 2026-12-30 UTC | BD-203 · [Follow a quote through a fresh installation](README.md#audit-a-quote-a-paid-stop-or-a-ticket-trace) | Exercise the extracted W0 table in isolation. Check 31 installed CLI responses and the nine-step ticket trace. Recompute the price, pin the material bundle and require the complete prerequisite history in either export order. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Measure all synthetic cases with one selector](README.md#inspect-the-active-known-answers) | Recompute 31 active cases and compare their assigned units, fixtures and answers. Keep the evidence requirements for the seven landfill cases separate. |
| Unreleased | 2026-12-30 UTC | BD-090 · [Replay all twenty arrivals at a transfer station](README.md#when-does-queueing-change-the-cheaper-trip) | Run cases 26–29 and 49. Show the change in cost when arrivals cluster and check the downloaded input and answer against a separate schedule. Keep the intake refusal ahead of pricing. |
| Unreleased | 2026-12-30 UTC | BD-084a · [Check when an offer displaces existing business](README.md#compare-the-years-of-lost-contribution) | Price the same volume on two schedules in the CLI and browser. Show each year’s remaining space, refuse a delivery that cannot fit and let a separate reader verify the saved quote. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Compare average and marginal disposal costs](README.md#inspect-the-active-known-answers) | Run nine valuation cases with dated payments and one-year path constraints. Retain the one-dollar difference in case 41 and the infeasible loss of capacity at the limit in case 86. |
| Unreleased | 2026-12-30 UTC | BD-014 · [Pin the density used by a conversion](README.md#restore-the-w0-material-tables) | Check units, material state and installed evidence during a preview. Preserve the reviewed bundle and caller in the next command. Refuse an ambiguous tonnage or a changed pack before returning a volume. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Check which limit forces another dump](README.md#inspect-the-active-known-answers) | Execute cases 22–24. Separate paid minutes, body volume, legal payload and the chance of crossing the load threshold. |
| Unreleased | 2026-12-30 UTC | BD-239 · [Dispatch the optional lift](README.md#does-a-38-lift-pay-for-the-extra-trip) | Compare the truck’s day with and without the extra pickup in Rust and in the browser. Keep the failed legs visible and check 471 changed schedules against the independent enumerator. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Carry the measured fill rates into cell timing](README.md#inspect-the-active-known-answers) | Execute cases 05 and 06 on the active revisions. Preserve all three volume definitions and compare the exact cell life with the construction lead before rounding. |
| Unreleased | 2026-12-30 UTC | BD-016 · [Check a forecast-backed claim after a breach](README.md#check-a-forecast-backed-claim-after-a-breach) | Follow the linked registration across revisions, keep the first actionable breach on its own scoring basis and check a superseding estimate. Pin the store, monitor and ledger prefix on a preview. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Explain the California comparison](docs/twin-known-answers.md#which-comparisons-change) | Trace all 190 eligible pairs through the two density assumptions and seven missing site-years. Keep the detailed comparisons local and the aggregate counts in case 76. The locked short-ton answer still fails. |
| Unreleased | 2026-12-30 UTC | BD-236 · [Reprice a checked pair of readings](README.md#check-a-saved-comparison-and-interpret-readings) | Show the last losing cent, first break-even or better price and first strictly positive margin over the joint ranges. Indicate when a limiting density is excluded and no exact tie is possible. Keep the original quote and the measurement budget unchanged. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Replay the landfill cases from the mirror](docs/twin-known-answers.md#replay-from-the-admitted-federal-mirror) | Share one verified set of 97 federal pages across California and Texas. Check state capture time, retain the original projection digests and report missing or changed evidence with the recovery action. California still differs on five outputs. |
| Unreleased | 2026-12-30 UTC | BD-024 · [Compare cell fill time with construction](web/src/density.ts) | The worked density example now follows the same placements into a 600,000 yd³ cell. Moving the build time from 9.00 to 9.01 months changes the net reading from roughly six hours spare to one hour short, even though it still shows 9.01 months to fill. The comparison uses unrounded volumes, shows equality explicitly and calls for a new survey when the readings disagree. |
| Unreleased | 2026-12-30 UTC | BD-241 · [Ask a saved edition](docs/capacity-review.md#ask-a-saved-edition) | Query both capacity studies with the approved local reader and release. Check the receipt and snapshot through the read, detect switches away and back, and verify any linked queue without moving the active edition. |
| Unreleased | 2026-12-30 UTC | BD-231 · [Compare a proposed Texas shortlist](README.md#compare-your-own-texas-shortlist) | Show the pairs reached by both choices, the pairs unique to each and their reach at four stress widths. Keep the original ranking, distinguish unrounded filings from the saved join and refuse to verify a missing optional review by digest. |
| Unreleased | 2026-12-30 UTC | BD-238 · [Check the three prices at the queue](README.md#review-texas-discrepancies-beside-the-ranked-queue) | The queue replay checks break-even, the first profitable counter and the last price that always loses money. It verifies the altered counter against the original quote. The saved-run reader challenges each price by a cent. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Rebuild state comparisons from federal filings](README.md#rebuild-the-texas-comparison) | Read 97 admitted HH pages for Texas permits, California records, site reviews and the contradiction queue. The store can supply ECHO separately. Check the independent state and quote times and the retained Texas balances before accepting a replay. SWIS stays local. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Rebuild the native twin inputs](README.md#rebuild-the-native-twin-inputs-from-an-admitted-mirror) | Recover disposal and identity arrays from the admitted HH and LMOP pages. Check each pair against the archive output and keep the later admission time on the restored crosswalk. The source replay retains both candidates for 1007615. The identity count remains 1,119 of 1,125. |
| Unreleased | 2026-12-30 UTC | BD-238 · [Check an offer from the calculator](README.md#check-an-offer-from-the-calculator) | Carry the selected offer from the home page, save the profile and answer, and check both offline. An invalid edit clears the stale price. The reader checks the proposed counter and measurement, supporting values and any read-only plan against the supplied profile. |
| Unreleased | 2026-12-30 UTC | BD-001 · [Reopen a cited EPA quantity](README.md#trace-a-balance-to-the-original-rows) | Check one reporter's disposal methods, design capacity or empty table marker against a restored mirror. A saved national history can now retrieve just the pages it cites. Each row keeps its source value, position and snapshot identity. |
| Unreleased | 2026-12-30 UTC | BD-050 · [Follow a material condition to its source](README.md#look-up-one-material-property) | The lists group their commands by property, then offer each exact material, basis and condition set with a bundle pin. The two equal OCC-11 density estimates retain their separate sources. A pinned read or preview checks the tables and sidecar again. |
| Unreleased | 2026-12-30 UTC | Website · [Write Storm's source line with one function](docs/website-twins.md#twin-by-twin) | Storm's source line now also says how far the traced landfill rises above the ground around it and what it gained between two lidar surveys, and the page as built said only the sentence before them, so the line took a third row at 1100 px once the scene ran and Storm's hint moved 19 px after it showed. The scene and the page as built now take the whole line from `siteLine` (`web/src/figures/storm.ts`, `web/src/stages.ts`). |
| Unreleased | 2026-12-30 UTC | Website · [Draw every square on its newest lidar, measure each traced landfill on it, and what it gained between surveys](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The 3DEP service, asked for a 6.25 m square, served an older survey at 1,616 of 4,310 squares (Juniper Ridge's was its 2010 lidar). `web/src/surveyed.ts` now draws each survey alone and lays them newest first; 1,770 grounds changed, each recorded by SHA-256. Each of the 2,052 traced landfills is measured on that ground, naming the lidar years under it, and 1,062 also carry what they gained between the two surveys flown furthest apart, levelled on the ground around them; for ledger landfills, the tonnes filed in between. SciPy and NumPy references check 14 measurements and 6 landfills' survey pairs. A 1 m survey levels ploughed soil as well as a pond and leaves a pond under 2 acres a decimetre higher in places, so `cover` (`web/src/models/ground.ts`) now takes such a small piece for water only if it is also dark or bluer than red. |
| Unreleased | 2026-12-30 UTC | Website · [Say Storm's traced landfill in its source line from the first frame](docs/website-twins.md#twin-by-twin) | Storm's source line says the amber line is the landfill as traced on its photograph, but only the scene wrote it, so the line took another row once the scene ran: on a phone the chapters below Storm moved 19 px down the page as their own addresses opened them. The page as built now says it of the first landfill, as the scene does (`web/src/stages.ts`). |
| Unreleased | 2026-12-29 UTC | BD-001 · [Recover the EPA registry comparison](README.md#look-up-a-landfill-nationwide) | A national query can recover the ECHO download from the same mirror as the filings. It checks a separate snapshot and response at the later ECHO cut, keeps the 98 site pages reusable and shows a shared registry ID even when the other reporter falls outside the selection. |
| Unreleased | 2026-12-29 UTC | BD-014 · [Check pinned evidence before a read](README.md#search-a-pinned-federal-index) | A plan for a site, set, owner, twin view, claim or source query now reports the actual refusal for an unavailable release, changed file, forbidden use or disputed quantity. A ready plan gives the caller one command to recheck the same evidence and grant at the same cut. [Claim reads](README.md#follow-a-claim-refusal) pin the resolved store even when it came from the environment. |
| Unreleased | 2026-12-29 UTC | BD-001 · [Recover the federal inputs to private state cards](docs/state-records.md#prepare-the-file) | The Texas and California card builder can use the same 98 recovered federal responses as the national reader. It checks the state receipts against the requested cut, keeps the state output separate and reproduces the original card pins. |
| Unreleased | 2026-12-29 UTC | BD-032 · [Follow a state revision in the installed CLI](README.md#try-the-installed-cli-from-any-directory) | Search opens the matching listing at the same date and under the same authority. Two synthetic files let you compare a state correction with its earlier filing from any directory. The noun catalog defines the 43 concepts in §44.4 and shows which related commands are built. |
| Unreleased | 2026-12-29 UTC | BD-023 · [Bound the end-to-end step runner](tests/e2e/harness.py) | The runner drains both output streams while writing input. A child can return a large response or reject a header before consuming the request. A blocked write now respects the step deadline and preserves partial output for diagnosis. |
| Unreleased | 2026-12-29 UTC | BD-001 · [Look up a landfill from a restored mirror](README.md#look-up-a-landfill-nationwide) | National queries can now read the federal filings and program listings without the original archives. They can reuse the 98 pages saved by the site index builder, verify every page against the native mirror at the requested cut and preserve the source rows behind each year. |
| Unreleased | 2026-12-29 UTC | BD-016 · [Compare forecasts across releases](README.md#compare-forecasts-across-releases) | A revision seen on either side now keeps the entire comparison group visible. The leaderboard and monitor show the same target periods, paired losses and exclusions. Forecast details and triage distinguish a late publication from late retrieval or admission and keep the declared target separate from corrections. |
| Unreleased | 2026-12-28 UTC | BD-050 · [Read both intervals in a density conversion](README.md#restore-the-w0-material-tables) | A worked example for ten metric tons of loose municipal waste shows how the decimal precision of the volume differs from the uncertainty of the estimated density. |
| Unreleased | 2026-12-28 UTC | BD-240 · [Check the tests behind each file heading](README.md#repeat-both-builds-in-a-second-checkout) | The public site builder checks every test file for results, counts distinct passes and matches the named skip and final totals. A new run needs at least 440 passes. Earlier illustrated builds still replay at their original minimum. |
| Unreleased | 2026-12-28 UTC | BD-050 · [Keep material readings with the selected installation](README.md#restore-the-w0-material-tables) | If the nearest installation lacks packs or a sidecar, the CLI names the missing input. Bare triage shows a hold. Set FWASTE_WASTEDB_ROOT to select a different installation. |
| Unreleased | 2026-12-28 UTC | BD-240 · [Verify the inputs and tools for each public map](README.md#repeat-both-builds-in-a-second-checkout) | Offline replay recognizes all four releases, including the 4,386-site Daymet maps with 1,846 and 9,868 aerial files. It checks the federal data, aerial selection, compiler settings, package versions and browser tests for each release. The builder counts each passing test once. |
| Unreleased | 2026-12-28 UTC | BD-050 · [Identify the measurement used in a conversion](README.md#look-up-one-material-property) | The evidence reference in a conversion now matches the same claim in a lookup. Similar claim names stay distinct, and changing only a limit changes the reference. |
| Unreleased | 2026-12-28 UTC | BD-050 · [Carry density precision into conversions](README.md#look-up-one-material-property) | A table entry of 1.3350e2 kg/m³ now carries a value of 133.50 and a quantum of 0.01 through mass and volume conversions. Each bound keeps its own precision. |
| Unreleased | 2026-12-28 | Website · [Look at every photographed landfill without a ledger, trace the 1,278 that show, and open Storm on them](docs/website-twins.md) | Helper agents judged all 3,416 photographed squares of the landfills drawn without a ledger, eight to a sheet and without their names: 1,278 show a landfill plainly (78% of those from subpart HH, 50% from LMOP, 23% from the states' lists), 1,059 may show one and 1,079 show none. The 1,278 were traced as the ledger landfills were, and 1,243 footprints now ride in the extract: the Storm cell opens on the landfill, and the Storm ground draws its amber edge. A second trace of 30 random squares overlapped the first by 0.88 on average; every look and trace is the same model. The 1,081 squares that show no landfill are marked `unseen`, and their Storm source line says the record's point is likely off the landfill. Terrain, rain and the lidar pair are unchanged. |
| Unreleased | 2026-12-28 | Website · [Trace every landfill with a ledger on its photograph, and open Storm on it](docs/website-twins.md) | Helper agents traced each of the 894 landfills with a ledger on a 32 by 32 grid of 50 m cells over its NAIP photograph and a hillshade of its 3DEP ground: 452 squares show the whole landfill, 357 part of it, 37 none and 48 were left unsure. A second trace of 50 random squares agreed on all 50 about whether a landfill shows and overlapped by 0.80 on average where both marked one; both tracers are the same model. The 809 footprints are in `web/src/footprints.json` and ride in the extract. The Storm cell now opens on the landfill: on the busiest drainage path of 40 ha or less with at least half the cell on the footprint, where one exists. Before, it opened on the busiest path near the middle, often in the woods beside the landfill. An amber line on the Storm ground marks the traced edge. Above-grade volume over the traced footprint puts the filed tonnes at a median 1.69 t/m³, so most fill lies below the old grade; docs step 4 says why the base must be estimated. |
| Unreleased | 2026-12-28 | Website · [Move 92 more Storm twins with a ledger onto their landfill](docs/website-twins.md) | A third round of blind pairs covered every other landfill with a ledger whose filing names an LMOP record outside the filed square: 199 pairs. The main session and a fresh helper agent agreed on 178 and never chose opposite squares. 93 showed the landfill only in the LMOP square, and 92 of those now stand there, 0.8 to 50 km from the filed point. Lea County NM was filed among oil pads 50 km away. Altamont CA stays put, because the Python studies' answers that the Storm twin is checked against were computed on its filed window. A moved landfill now also goes by its LMOP record's name when the extract looks for the same landfill in other lists. That finds American Landfill Inc beside the filing for American LF, and Chaffee Landfill, which had been drawn twice. 43 records beside moved landfills are left out as the same landfills: 4,330 twins, 3,436 without a ledger. The illustrated edition has 9,767 files. |
| Unreleased | 2026-12-27 | Website · [Move 49 Storm twins without a ledger onto their landfill](docs/website-twins.md) | For 141 landfills that file under subpart HH without a ledger, the LMOP record their filing names lies outside the filed square. Two blind passes, the main session and a helper agent, saw the landfill only in the LMOP square for 50 of them. 49 now stand there, 0.8 to 78 km from the filed point: Mayaguez PR was filed on Mona Island. North Miramar stays put, since LMOP gives it West Miramar's point; the extract now refuses a move that lands within 0.5 km of another filer. 14 records drawn beside the moved landfills are now left out as the same landfills, and one listed site an old point hid is drawn: 4,373 twins, 3,479 without a ledger. The illustrated edition has 9,852 files. |
| Unreleased | 2026-12-27 | Website · [Leave out the squares NAIP shows black](web/src/aerial.ts) | The squares of two landfills on bases, Edwards Air Force Base CA and the Nevada Test Site NV, were solid black. The Planetary Computer's NAIP quads cover them without showing the ground, and only the USGS service's path looked for black. Both paths now refuse a square with more than 1% of its blocks black. The lossless path counts only exactly black blocks, so deep water still passes: the prairie potholes around Devils Lake ND fill 2% of that square's blocks under the old 1.5% line and none at 0. Of the edition's 4,371 photographs, only those two have an exactly black block. The two twins stand on the 25 m terrain window, and the illustrated edition goes from 9,868 files to 9,864. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Start the Storm compactor alongside the tank farm](README.md#repeat-both-builds-in-a-second-checkout) | Storm can build the compactor while waiting for the ground, tanks and first frame. The scene still waits for both machines before it reports readiness. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Make the displayed example replayable](README.md#repeat-both-builds-in-a-second-checkout) | The static E124 quote uses the same UTC instant as the command in the public rebuild. Its copyable JSON keeps the spaces the engine wrote. Changing the offer still uses the current time. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Keep surveyed trees within the scene limit](README.md#repeat-both-builds-in-a-second-checkout) | Some illustrated scenes went over budget while others left room for eligible trees. The sampler now chooses across the whole survey and stops at 12,000 or 30,000 trees, or earlier if there are fewer eligible positions. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Check playback and both chapter links](README.md#repeat-both-builds-in-a-second-checkout) | Chrome checks three changes in the wheel track and the speed gauge, then checks both again after a pause. Each press of Share must show its own confirmation and leave the chapter address on the clipboard. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Read the expanded aerial selection](README.md#repeat-both-builds-in-a-second-checkout) | The second builder accepts the four letter prefixes used in federal site IDs, keeps their case and checks each filename against the allowed site or shared map forms. All 9,947 release inputs passed both Python readers. |
| Unreleased | 2026-12-27 | Website · [Say how often each source's square shows its landfill](docs/website-twins.md) | A contact sheet of 18 squares from each source shows how often its landfill is actually in the square. Subpart HH's points show it in 8, LMOP's in 4, the states' lists' in 1 and RCRA's in 7; subpart TT's points sit on the plant and show its landfill in 2. Weighted by source, 16% to 48% of the 3,474 twins without a ledger stand on their landfill. Docs step 7 now gives these figures in place of "about 10 of 24". |
| Unreleased | 2026-12-27 | Website · [Photograph the squares of 3,478 more Storm twins](docs/website-twins.md) | 4,368 of the 4,386 Storm twins now stand on a photographed 1.6 km square and the ground every 6.25 m, up from 890. This covers all 894 with a ledger and 3,474 of the 3,492 without. Trees from USGS lidar surveys are drawn at 1,124 of them, up from 58. Photographs come from the Planetary Computer's copy of NAIP; Alaska, Hawaii and Puerto Rico, which NAIP does not fly, use the USGS NAIP Plus service. The points of the twins without a ledger have not been checked: on a contact sheet of 24 of their squares, about 10 show a landfill plainly. The pinned illustrated edition has 9,868 files. |
| Unreleased | 2026-12-27 | Website · [Count each square's trees once, without unpacking them](web/src/data.ts) | Every call of place() decoded a landfill's whole tree survey just to count the trees. With surveys at 1,124 landfills, one pass over all 4,386 twins took 4.8 to 8 seconds. The count now reads the bytes that end a number and is kept for each landfill: the first pass takes 2.5 seconds and later ones 0.3 to 0.5. The counts are the same, all 18,498,247 trees of them. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Limit recovery inputs to the stated population](README.md#look-up-one-material-property) | A California paper estimate remains available in a California lookup. Applying it to all US paper now gives FWASTE-REF-204 and names the extra condition. A matching national estimate still changes the balance. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Check the population behind each fraction](README.md#look-up-one-material-property) | A W0 mixture must use shares of one wet mass generated in the US in 2018. The moisture percentages of food, wood and Other add to 100%, yet refer to three different masses. The reader rejects that combination. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Reject undecodable command arguments](README.md#try-the-installed-cli-from-any-directory) | An argument that is not valid UTF-8 now gives a usage envelope and exit 2 before the command can create any files. The CLI tests pass invalid bytes through the operating system. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Check each sidecar field in the CLI](crates/fwaste-cli/tests/wastedb_cli/sidecar.rs) | The installed tests remove required fields and mixture components one at a time. They also check that editing an optional note changes the bundle digest while preserving the original measurement. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Preserve the caller on a retry](README.md#try-the-installed-cli-from-any-directory) | The CLI checks a caller’s name before any export. If a mandate path cannot be represented exactly, the refusal gives instructions for keeping the same caller, path and observation time. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Keep export paths exact](README.md#export-the-reviewed-w0-sources) | The pack and compiler commands check that the requested path can be printed exactly before writing files or checking a comparison directory. Paths outside Unicode NFC give a refusal with a next action. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Check one-sided density intervals](README.md#look-up-one-material-property) | An unstated limit no longer hides a conflict with the other limit. A loose-waste card capped at 178 kg/m³ refuses a 600 lb/cy truck measurement. A matching source still needs both limits for a point estimate. |
| Unreleased | 2026-12-27 | Website · [Read every lidar survey with one decoder](web/src/laser.ts) | Fetching surveyed trees made a new laz-perf decoder for every square, and each kept its WebAssembly memory: a run over a thousand landfills held 36 GB. One decoder now reads every file. Reading the same 150 m square 30 times, memory stayed between 29 and 42 MB, where the old code climbed from 64 to 321 MB. The trees it finds are byte for byte the same. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Test manual playback after autoplay rests](web/src/smoke.ts) | A slow scene can pause itself while Chrome takes the first three clock readings. The smoke test now presses Play before those readings, checks that Pause holds the clock still and confirms that the clock advances again on resume. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Find a landfill by its full name](web/src/client/sites.ts) | Storm now puts exact names ahead of larger prefix matches, including when the query adds the town, state code or state name. The [search tests](web/src/twin.test.ts) cover S&S and Utqiaġvik, two sites that could disappear from the seven results. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Check the kit before cloning](README.md#repeat-both-builds-in-a-second-checkout) | The second builder checks both engine records and all 1,925 files before it creates a checkout. Refusal bytes now agree across Python runs. The current suite needs 432 passes and the named geometry skip. |
| Unreleased | 2026-12-27 UTC | BD-240 · [Verify the current aerial kit](README.md#repeat-both-builds-in-a-second-checkout) | The second builder now checks all 1,846 aerial names and digests against the reviewer’s separate selection before it creates a checkout. [Tests](tests/e2e/bd-240/test_kit.py) cover the old count, missing and extra files, reordering, renaming and substitution. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Check the sidecar field limit](README.md#look-up-one-material-property) | The [pack verifier](tests/e2e/bd-050/check.py) compares 122 sidecar values with the 388 fields required to select the 97 claims. The field share is at most 31.45%. [Tests](tests/e2e/bd-050/test_trace.py) cover all four selectors, equality at 40% and a longer member list with the same entry count. |
| Unreleased | 2026-12-27 | Website · [Storm's opening line names NASA beside NOAA](web/src/home.ts) | The Storm chapter opened with "NOAA's daily rain falls on USGS terrain", but 188 twins now replay NASA's Daymet. It now reads "Daily rain from NOAA and NASA falls on USGS terrain around a real landfill", and each twin's own source line still names its gauge or grid cell. |
| Unreleased | 2026-12-27 | Website · [Storm twins on NASA Daymet rain in Alaska, Hawaii and Puerto Rico](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The Storm twin now runs at 4,386 US landfills, up from 4,198, and every landfill on the site has one. NOAA's nClimGrid-Daily covers only the contiguous states. Landfills outside it, and on its cells with no value, now replay 2025 from Daymet: NASA's 1 km grid of daily weather, built at Oak Ridge National Laboratory. That reaches the last 4 landfills with a ledger that had no twin (3 in Hawaii, 1 in Puerto Rico), and 184 more drawn by their ground and rain alone, 168 of them in Alaska. Against the 10 NOAA gauges with a whole 2025 within 3 km of a landfill there, Daymet's year is 1.15 of the gauge's at the median (0.59 to 1.97). Adak and Shemya, on the Aleutians past the edge of the map's relief, are left out. |
| Unreleased | 2026-12-27 | Website · [Storm twins for 1,905 landfills from the states' lists, subpart TT and RCRA](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The Storm twin now runs at 4,198 US landfills, up from 2,293. The 1,905 new ones are landfills too small to file under subpart HH and missing from LMOP: 1,696 from EPA's Disaster Debris Recovery Tool, which gathers the states' lists of landfills; 182 industrial waste landfills that file under subpart TT; and 27 hazardous waste landfills from RCRA reports. By what they take, 725 are for household waste, 966 for construction and demolition debris, 182 for industrial waste and 32 for hazardous waste. Each stands on its own 3DEP ground and replays a year of NOAA rain, from a gauge within 25 km or else its nClimGrid-Daily cell. 1,518 listed records that stand where a landfill is already drawn are left out as duplicates, by the rule used for LMOP. Also left out: 190 with no whole window and rain (176 of them in Alaska, outside the rain grid), 8 off the map and 4 with no point. The 894 landfills with a ledger and the 1,403 from step 7 are unchanged, apart from two names whose capitals the extract now keeps (LLC, RDF). |
| Unreleased | 2026-12-27 UTC | BD-240 · [Recount annual rainfall](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The 118 sites using NOAA grid cells have a median annual total of 1,088.9 mm. The note now gives both middle totals. The four public data files are unchanged. |
| Unreleased | 2026-12-27 | Website · [Storm twins for 1,403 landfills without a ledger](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The Storm twin now runs at 2,293 US landfills, up from 890. The 1,403 new ones have no years of filed tonnes: 440 file under EPA subpart HH but their filings do not add up to a ledger, and 963 are in EPA's Landfill Methane Outreach Program with no subpart HH filing linked to them. Each stands on the point its filing or LMOP record gives, on its own 3DEP ground and a year of NOAA rain (a gauge within 25 km, or its nClimGrid-Daily cell), and is named as that record names it. LMOP records that are most likely a landfill already drawn are left out: 14 within 0.5 km of a filing landfill or within 3 km and sharing a word of its name, and 8 within 0.5 km of an LMOP landfill drawn before them. Space and Gas still run only on the 894 with a ledger, which keep their columns on the map; the Storm twin's search now finds all 2,297 landfills. None of the 1,403 has its photographed square yet. The 894 landfills with a ledger, their gauges and the map's points are unchanged, field by field. |
| Unreleased | 2026-12-27 | Website · [118 more landfill twins, on NOAA's gridded rain](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | Where no gauge within 25 km has a whole year of rain, the Storm twin now replays 2025 from NOAA's nClimGrid-Daily, using the 1/24 degree cell that holds the landfill. That draws 118 more landfills, 890 of the 894 that report to EPA under subpart HH. The other four are in Hawaii and Puerto Rico, outside the grid. Before it was used, the grid was compared with 29 landfills that have a whole 2025 gauge within 3 km: at the median its year is 0.98 of the gauge's, and the two agree day by day with a correlation of 0.84. These twins name the grid cell, not a gauge, as their source. All 118 have photographed squares; cut at the filed point, about 35 of them show no landfill plainly, and step 1 will judge their LMOP points. The 772 twins drawn before are unchanged, field by field. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Check the material compiler’s content IDs](README.md#exercise-a-local-material-compiler) | The [replay](tests/e2e/bd-050/test_matdb.py) can now use a trusted local `b3sum` to [recompute v3 identifiers](tests/e2e/bd-050/content_ids.py) and check each decision against its source row. It catches a paper estimate citing its upper bound even when the ID agrees with the wrong citation. Both modes require all nine decision fields and a nonempty explanation. Replay grants no reuse rights. |
| Unreleased | 2026-12-27 UTC | BD-050 · [Verify the remedy for a crossed material packet](README.md#exercise-a-local-material-compiler) | When the food packet replaces the paper packet, the [compiler exercise](tests/e2e/bd-050/matdb.py) and [replay](tests/e2e/bd-050/test_matdb.py) require the refusal to identify the original directory and direct the reviewer to the active bundle at the same time. They catch a switch to the packaged reference even when the response and step log agree. |
| Unreleased | 2026-12-26 | Website · [73 more landfill twins, on 2024 rain](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | Each storm twin now replays the newest whole year of daily rain at the nearest NOAA gauge within 25 km: 2025 where a gauge has all of it, otherwise 2024. That draws 73 landfills that had no twin, 772 in all. A 2024 twin runs all 366 days (8,784 hours), and its calendar has a February 29. The 699 twins drawn before are unchanged. 122 landfills still have no twin, because no gauge within 25 km has a whole year of either. All 146 files of the new squares were fetched and pinned; about 20 of the squares, cut at the filed point, show no landfill plainly and join the squares to judge. The share cards now show the number of twins instead of "8,760 hours in every run". |
| Unreleased | 2026-12-26 | Website · [68 more landfill twins moved onto their landfills](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | 84 twins now stand on EPA's Landfill Methane Outreach Program point for their landfill instead of the greenhouse-gas filing's point, which missed it. Among the 68 new ones, Salt Lake Valley UT was filed 15 km away and Pine Bend MN sat in a wooded suburb. Claude judged 131 pairs of squares in two blind passes, with each pair drawn in random order; the passes agreed 110 times and never chose opposite squares. Every moved landfill's photograph, ground and lidar trees were fetched again at its new point, and all 84 squares were viewed. The photograph tests that named moved landfills now read spots from their new squares. Two things a person sees plainly that the photo reader misses, woods at Dubuque and a green pond at Arrowhead, are recorded as known misses. |
| Unreleased | 2026-12-26 | Website · [Why 195 landfills have no twin square](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The roadmap on the twins page gains a step: 195 of the 894 reporting landfills have no square, though every one has a whole terrain window. None has a NOAA gauge with a whole 2025 of daily rain within 25 km, which the Storm twin needs. For 73 the nearest whole year is 2024; the other 122 need a gridded rain source such as NOAA's nClimGrid. |
| Unreleased | 2026-12-26 | Website · [Repeat-lidar step restated](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | The twins page said that measuring fill between two lidar surveys at more landfills waited for disk room. That room now exists, and the real obstacles are recorded instead: USGS has flown two or more surveys over 557 of the 926 reporting landfills, but outside Juniper Ridge the 47 compared windows moved 3 to 9 cm at their edges between surveys, about as much as their average change. Each pair needs that offset removed, and its window centred on the landfill, before a volume means anything. |
| Unreleased | 2026-12-26 | Website · [Release check accepts the 16 refetched squares](web/src/release.ts) | Moving 16 landfills to their LMOP points meant fetching their aerial photographs and ground again, and the surveyed trees of the two with lidar. A release build checks the photograph set against a reviewed digest, and it would have refused the new set. Each of the 16 new squares was viewed and shows its landfill; the digest now names that set. |
| Unreleased | 2026-12-26 | Website · [16 landfill twins moved onto their landfills](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | For 16 landfills, the point in the EPA greenhouse-gas filing missed the landfill. The twin's 1.6 km square showed downtown Irving TX, homes and hills beside Simi Valley CA, farmland or forest. EPA's Landfill Methane Outreach Program point for the same landfill shows it plainly. Each now stands at that point, with its terrain and rain gauge from the same federal records (`web/src/located.json`). Claude judged both squares for each in two passes that did not see each other's answers. Of the 699 photographed landfills, 267 have the two points 0.8 km or more apart, so more moves will follow. The twins page also records the footprint methods tried: a photo classifier reached 0.42 overlap with traced footprints, and tracing by eye 0.73. |
| Unreleased | 2026-12-26 | Website · [Second footprint try recorded](docs/website-twins.md#toward-a-twin-of-every-us-landfill) | A second way of finding a landfill's footprint from elevation alone, sized to the filed area, outlined the wrong ground at all four landfills checked against their aerial photographs: ridges beside a canyon fill, a factory across a river, an old mound, a small pile. The twins page now says why, and that the next method will read the photograph itself. |
| Unreleased | 2026-12-26 | Website · [What each twin is made of](docs/website-twins.md) | A new page lists the federal data behind the site: 894 EPA-reporting landfills, 699 of them with a USDA aerial photograph and USGS ground, 58 with surveyed trees, and one flown twice by lidar. For each of the seven twins it says what is measured, what is designed and which engine computes it. For example, Space and Gas still stand on a model mound built from the filed area, while Lidar is measured throughout. It ends with the steps toward a twin of every US landfill and their status. |
| Unreleased | 2026-12-26 | Website · Build the flare's burners and the leachate tank's ladder in smaller steps | The gas plant twin's longest step was the flare's gas train and burners, 636 parts that took 123-197 ms in Chrome with the processor slowed fourfold; the yard's was the leachate tank's ladder, gauge and manway, 394 parts. Both are split, so no step of the skid, flare or yard adds more than 284 parts, and the machines are unchanged. The flare's longest step is now 60-109 ms in the same probe. |
| Unreleased | 2026-12-26 | Website · Make the worn paint's noise, the gas plant's textures and the light rigs between frames | The worn paint's noise was made at once while the models loaded (30-34 ms in bun), three gas plant textures at once by their first part (11.5-25 ms), and a light rig's tractor and trailer body in one step each. All are now made in steps of at most 5 ms, the noise filled before any material using it is compiled, with the same pictures and machines: the longest cold step for the fill crew fell from about 24 ms to 10 ms, and for the gas crew from 14-22 ms to 9 ms. |
| Unreleased | 2026-12-26 | Website · Read the national map's relief in steps | The national map read its whole relief in one step, about 65 ms on an emulated phone, mostly a land mask made a sample at a time through a mapping function. Reading now takes three steps and the mask a plain loop: the longest step fell from 8-16.5 ms to 3-8 ms in bun, and the country built is the same. |
| Unreleased | 2026-12-26 | Website · Build a landfill's ground before it is shown | Picking a landfill built its ground block and the working face's litter shapes at once, 40 to 70 ms of CPU in bun in one frame. They are now built a few rows or a kind a step while its shape is worked out, and the ground drawn is the same. |
| Unreleased | 2026-12-26 | Website · Lay the waste heaps a kind of thing a step | The heaps the page photographs made all fourteen litter shapes in their first steps and filled every copy in their last, 61 ms of one step on an emulated phone. Each kind's shape and copies now get a step of their own: the longest steps fell from 7-15 ms to 4-6 ms in bun, and the heaps are the same. |
| Unreleased | 2026-12-26 | Website · Build the plant's machines, the rigs and the gravel in short steps | The blower skid, flare, yard, compactor and rigs merged or made most of a machine in single steps, and the soils' gravel map was made in one, which held an emulated phone's page for 80 to 280 ms. Merges now stop every 6,000 vertices and builders at each part: the longest step fell from 15-30 ms to 3-6 ms in bun, and all 13 models checked are byte for byte the same. |
| Unreleased | 2026-12-26 | Website · Grow every tree a little at a time | A tree was grown in a handful of steps, and on an emulated phone single steps held the page for up to 190 ms while the twin in view animated. Each habit now grows a whorl, a tier or a few hundred sprays a step, and the wood and leaf cards are built in chunks: the longest step went from 93 ms to 4.8 ms, and all 300 trees are byte for byte the same. |
| Unreleased | 2026-12-26 | Website · Work out a landfill's design in steps, not in the pick | The Space and Gas twins worked out a landfill's design (slopes, pit and crown fitted to its permitted volume) in the task that handed it over: 150 to 250 ms on an emulated phone. It is now a generator run a few milliseconds a frame (35 steps, the longest about 5 ms), and every design is bit for bit the same: 459,578 readings over 12 sites. |
| Unreleased | 2026-12-26 | Website · Work out the hero's truck trips in steps, not at import | The three rigs' trips and the compactor's round in the hero's landfill were worked out when its script loaded, in one task that held a phone's page for about 300 ms as a reader scrolled toward it. They are now worked out a bisection step at a time in the time the page has spare, before the scene is built, and come to the same numbers: 266,016 compared, none different. At CPU ×4 and phone width, the frame that loads the hero's script falls from 418–433 ms to 108–119 ms. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check the programs named in a material run](README.md#exercise-a-local-material-compiler) | The [compiler replay](tests/e2e/bd-050/test_matdb.py) can compare the paths and SHA-256 digests of both programs with the files you supply. It detects a renamed compiler even if all 318 compiler commands in the catalog log use the new path. It reports when you skip this check. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check source references across material packs](README.md#exercise-a-local-material-compiler) | The [reader](tests/e2e/bd-050/compiled.py) checks that each number and unit has one nonzero ID across the build. The [replay](tests/e2e/bd-050/test_matdb.py) checks five substitutions, including a temperature given the pressure ID and a change to every temperature reference in the paper pack alone. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check decimal bounds before listing a claim](README.md#look-up-one-material-property) | The [W0 reader](crates/fwaste-core/src/wastedb.rs) compares the source decimals when a bound rounds to the estimate. An inverted interval now fails during bundle checks, replay and discovery. The [installation test](crates/fwaste-cli/tests/wastedb_cli/lookup.rs) follows the reference command and verifies that the installed files stay unchanged. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Read back the compiled material values](README.md#exercise-a-local-material-compiler) | The [binary check](tests/e2e/bd-050/compiled.py) compares both v3 builds with the W0 quantities, conditions and source records. It catches the same wrong value in both files even after a summary update. The [catalog replay](tests/e2e/bd-050/test_matdb.py) also catches a renamed claim or observation whose links still agree within the response. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check the installed W0 commands before a run](README.md#look-up-one-material-property) | The [installation check](tests/e2e/bd-050/installed.py) can propose all 114 commands and pin the executable by SHA-256. The [replay](tests/e2e/bd-050/test_installed.py) compares the recorded paths and the supplied program with the saved proposal. A [real CLI test](crates/fwaste-cli/tests/wastedb_cli.rs) checks that Rust and Python both reject a different command path even when the program bytes match. |
| Unreleased | 2026-12-26 | Website · Run Pack's compactor in a worker, ahead of the page | Pack's compactor runs in a worker of its own, a little ahead of the page, so its 8-second head start (1,920 engine steps) and its 240 steps a second leave the page's thread. The page moves on through the worker's steps with the same blend between them, so each frame shows the same state to the bit: `ahead.test.ts` compares every reading and column after each of 240 frames. At CPU ×4 and phone width the scene goes live after 10 s instead of 48 s, and runs at 38–51 frames a second instead of 12–20 before stopping. The throttle does not slow workers, so a real phone gains less. Without a worker, the machine runs on the page as before. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check the material catalog](README.md#exercise-a-local-material-compiler) | The optional [catalog check](tests/e2e/bd-050/catalog.py) compares 37 W0 estimates and both bounds in SI units, matches their observations and pack hashes, and checks 259 refusals outside the stated conditions. The [offline replay](tests/e2e/bd-050/test_matdb.py) checks the captured answers and refusal instructions against the public inputs. It can also reconstruct all 327 commands and check them against the saved step log. The catalog reports no listed basis for reuse. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Reuse the advertised conditions](README.md#look-up-one-material-property) | The reader and the CLI now use the same parser for W0 conditions. A malformed installed row fails with FWASTE-REF-100 before the CLI can list or select it. An [installation test](crates/fwaste-cli/tests/wastedb_cli/lookup.rs) reuses the returned conditions with spacing and ordering changes and checks six malformed inputs. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Keep the authority refusal intact](README.md#look-up-one-material-property) | A direct lookup that mistakes a regulatory convention for a measurement keeps the complete FWASTE-REF-200 refusal. The CLI identifies the M1 purpose command and offers a separate W0 inspection under the caller’s original authority. A [test](crates/fwaste-cli/tests/wastedb_cli/lookup.rs) compares the wire response to the core refusal and follows the inspection. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Replay the installed W0 lookups](README.md#look-up-one-material-property) | The [installation check](tests/e2e/bd-050/installed.py) selects all 97 claims from the public tables, checks the point and both bounds at their original precision, and follows the ambiguity and solid-density remedies. Its [replay](tests/e2e/bd-050/test_installed.py) detects exchanged sources even when both OCC-11 values are 593.3 kg/m³. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Keep the active bundle on export errors](README.md#export-the-reviewed-w0-sources) | An occupied destination now prompts for a new directory. A failed comparison suggests checking the active bundle at the same time and with the same authority. Only a failed input check needs the packaged reference. [Tests](crates/fwaste-cli/tests/wastedb_cli/matdb.rs) follow the remedy against a release that differs from the packaged copy. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Check the density source against its interval](README.md#look-up-one-material-property) | The reader converts an attached lb/cy literal to kg/m³ with exact unit factors. A source outside the stated interval returns FWASTE-REF-513 before lookup, export or conversion. [Boundary tests](crates/fwaste-core/tests/wastedb_w0/sidecar.rs) distinguish literals on opposite sides of each endpoint even when they round to the same binary float. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Look up a W0 property](README.md#look-up-one-material-property) | Select a property by material, basis and conditions. Physical values carry source precision, bounds, transferred evidence and the estimated knowledge state. Ambiguous selections return a command listing the available conditions. Market links carry no price. [CLI tests](crates/fwaste-cli/tests/wastedb_cli/lookup.rs) cover all 97 packaged rows and follow the recovery commands. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Exercise an external material compiler](README.md#exercise-a-local-material-compiler) | The [local check](tests/e2e/bd-050/matdb.py) runs two exports and two builds per material, checks the returned inputs and binary equality, and requires a refusal for crossed input packets. The [replay test](tests/e2e/bd-050/test_matdb.py) rechecks all 950 compiler decisions per run and challenges the source and output checks with altered copies. The result covers local repeatability only. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Export W0 material sources](README.md#export-the-reviewed-w0-sources) | The new export writes matdb manifests and properties for 37 EPA estimates. It carries the exact W0 bounds and composition in a companion, keeps seven index links separate, and names the 53 rows held for source or specification review. The CLI compares a complete export and optional compiler input packets with the selected bundle. The SRPN-56 limit now joins its density and moisture under `srpn_56`. This changes the W0 digest. Split grades and merged material IDs now fail the bundle check. |
| Unreleased | 2026-12-25 | Website · Kept number formatters; Storm's tank line kept between frames | Every figure on the site was formatted through a new Intl.NumberFormat, 80 µs each on a phone-speed Chrome; one formatter is now kept for each number of digits, with the same text. Storm's readouts fall from about 1.1 to 0.4 ms a frame while its year plays. Its calendar keeps the year's tank line and the wettest day until they change, with the same pixels. |
| Unreleased | 2026-12-25 | Website · The engine's first call is made in a worker | Chrome compiles the engine's functions on their first call, on the page's thread; the atlas's first question at load held a phone-speed page for 139-233 ms while it did. A worker started while the engine downloads now makes that first call with the same compiled module, whose code the page shares, and the atlas's first call falls to 16-40 ms. The release proof checks that the home and quote pages name the worker the build made. |
| Unreleased | 2026-12-26 UTC | BD-050 · [Keep each dry balance beside its methane estimate](README.md#check-a-paper-removal-calculation) | The paper removal report now gives the dry mass, methane volume and yield as exact ratios for both mixtures. It rounds once to four places, with ties to even. [The CLI test](crates/fwaste-cli/tests/wastedb_cli.rs) distinguishes 105.21205, which displays as 105.2120, from a value just above it. [Long division](crates/fwaste-core/src/ratio.rs) keeps a valid result when scaling its numerator would overflow. The [replay check](tests/e2e/bd-050/test_trace.py) catches a changed ratio even when the display stays the same. |
| Unreleased | 2026-12-25 | Website · Storm's cell and trees take less work | Storm rebuilds its landfill cell on every move of a slider and sorts its 12,008 trees against the haul road whenever the road moves. The road's points are now kept by square, so each tree meets only the road near it, and the cell's fixed layout is worked out once, its normals made on bare arrays to three's own numbers bit for bit. Everything uploaded for the cell hashes the same as before; at CPU x4 the trees' sort fell from 108 to 51-66 ms and a slider move's longest frame from 141-219 to 87-153 ms. |
| Unreleased | 2026-12-25 | Website · Storm's tanks and loading rack are built in steps | Storm made its loading rack at once while setting its scene up and its first leachate tank at once inside its first run, holding a phone's frames for 283 and 204 ms at a time. Both are now built a step at a time in the page's spare time, before the scene takes over from its still picture, and a tank the plan asks for later stands as soon as it is built. Every mesh of both hashes the same as before; with Storm open at CPU x4 the longest stall fell from 477-702 ms to 370-450 ms and the third longest from 335-379 to 154-235 ms. |
| Unreleased | 2026-12-25 | Website · a survey's trees are placed in short steps | The ground places a crown for each tree a lidar survey found between frames, but its first step looked at every surveyed tree at once after two sweeps over the whole cover: with the 34,432 trees of one site that step took 85 to 150 ms of CPU, a stall of a third of a second on a phone. The sweeps yield every 128 rows and the survey every 2,048 trees, and the neighbour lists the sweeps use are made once instead of for every square, so the longest step on that site is 6 ms and the whole job takes half the time. Every crown and the cover hash the same as before on three sites, bit for bit. |
| Unreleased | 2026-12-25 | Website · the compactor is built in short steps | The Machine's compactor is built between frames a step at a time, and some steps held a whole cab, crankshaft, camshaft, axle or differential: at four times slower processing, as on a phone, the page stalled for 200 to 500 ms at a time while a twin played. The cab, rear frame, driver, crankshaft, camshaft, idlers, axles, differentials and gearbox now yield between their parts, so no step adds more than the largest single gear (47,616 points, against 122,736 before), and Solid.add colours each point without making two arrays for it. Every mesh hashes the same as before, bit for bit; the five longest idle callbacks at CPU x4 fell from 102-231 ms to 75-173 ms. |
| Unreleased | 2026-12-25 | Website · each smoke job has ten minutes | At load 188 to 220 one smoke job's page never answered, and every job after it waited until the deploy's 40-minute limit stopped the run, reporting none of them and leaving its browser running. A job that has not finished in ten minutes now fails with "no answer in ten minutes", its pages are closed, and the rest run (checked with a planted job that never finishes). The chapter-page job closes each page's context once read. |
| Unreleased | 2026-12-25 | Website · the Machine catches up in the engine's own steps | Pack's twin works its 8 s head start in the page's spare time, a step between turns; a turn ends after the step that passes its time, and quarter-tenth steps (12 to 36 ms on a phone) let a 5 ms turn run to 47. pack.ts now steps a 240th at a time, the engine's own step, which reaches the same state bit for bit (pack-catchup.test.ts checks 240ths and quarters against whole steps). At phone size with the processor 4 times slower, turns more than 10 ms past their time fell from about 200 to about 55, and the 90th percentile turn from 79-86 ms to 55-56. |
| Unreleased | 2026-12-25 | Website · a twin's hint shows once it is placed | On a wide screen a twin's hint stands in the room its panels leave, which a script measures after the page is first drawn; until then it stood where the stylesheet guesses, so on a twin's own page it moved once, 9 px on Gas's at 1100, 34 on Storm's, 35 on Lidar's at 1440. Now, with scripts on, it waits unseen until it is placed (data-placed, set by hints.ts or stage.ts) and fades in there; on a phone and without scripts it shows at once, as before. The chapter-page smoke job follows each twin's hint from the first frame it can be seen in and fails if it moves: the live site fails it (Storm's moved 34 px). |
| Unreleased | 2026-12-25 | Website · three redrawn charts keep their height from the first | The price map, the weighbridge and the value of a yard were built at one width and drawn again at their plot's width, at a height that changes at one width, so each grew or shrank as it started: 167 to 199 px on a phone, 63 to 64 at 1100, 21 to 94 less at 1440. Money's own page (/money/) opened at the chapter and then moved it down the screen: a layout shift of 0.06 to 0.20 by width in Chrome, 168 px at 390 in WebKit. The page now carries each drawing for three plot widths in a box the figure's drawing replaces (home.ts fitted()); container queries in home.css hold the box at the height the figure will draw and show the nearest drawing, and onWidth (figures/lib.ts) no longer rounds the width. With the plot itself as the container, WebKit scrolled Gas's page 340 px on most loads; with the box, on none of 8. No figure of 17 changes height as it starts at 390, 768, 1100 or 1440. A smoke job opens every chapter's own page at 390 and 1100 wide and fails if the chapter's place on the page changes in its first 3 s: the live site fails it (/gas/ moved 63 px at 1100). |
| Unreleased | 2026-12-25 UTC | BD-050 · [Trace the change in methane potential after paper recovery](README.md#check-a-paper-removal-calculation) | The closure report now names each component's three source claims and gives its input and residual weights. The reader checks all nine materials, the 2.9% Other share, measurement conditions and exact uncertainty bounds. The [pack](tests/e2e/bd-050/run.sh) and [composition](tests/e2e/gate-mat-03/bd-055.sh) checks compare the Rust results with the public tables. |
| Unreleased | 2026-12-25 UTC | BD-050 · [Check W0 density claims and sidecar entries](crates/fwaste-core/src/wastedb/binding.rs) | All 24 packaged bulk densities now convert in both directions and retain their original basis. A cubic meter of loose HMS 1 gives an estimated 720 kg as received. Incompatible grades, source units, market links and pins produce refusals. The [installed CLI check](tests/e2e/bd-050/installed.py) follows both pin refusals to the packaged reference. Upstream comparison still needs the pinned reader. |
| Unreleased | 2026-12-25 UTC | BD-020 · [Check the sealer inside a private build directory](crates/fwaste-sealer/tests/seal.rs) | A private ancestor could hide the store from the second account in both test cases. The Linux test now starts that account in a directory the test owns and keeps the outer directory private. The witness must distinguish a visible sealed store from an unreachable one, with all six reads denied in each case. A deployed store still needs its own witness. |
| Unreleased | 2026-12-25 | Website · the twins' source lines keep their place for the engine's time | Under each twin, the engine's time replaces a phrase written into the page ("79 years, decade by decade" became "49 years of waste decayed over 79 years in 0.7 ms"). Where the two took different numbers of rows, the panels above moved as the reader watched: at 1024 by 900, Gas's rose 25 px. At 1100 wide, the machine's section shrank 25 px when its run came in from the worker, 15 to 20 s after load, and the page under it moved wherever the reader was. Tried every 4 px from 320 to 1920, the machine changed height at 27 widths, the fill at 25, Gas at 36 and Lidar at 15. Each twin's line now starts with what its engine will say, the time aside ("22,176 steps", "50 years of filling and settling"), and keeps the time's place unseen, with the time set in figures all as wide. No twin changes height at any of those widths now. A smoke job opens each twin at its chapter at 1024 and 1366 wide and fails if it moves as it first runs. Self-checked only. |
| Unreleased | 2026-12-25 | Website · the twins' hints are placed from the page's start | Over a twin's still picture, the hint ("Drag a corner of the box to measure") and its buttons stand in the room the panels leave. That room was measured only once the scene was built, and scenes are built one at a time, after the page stops scrolling, so a reader scrolling on saw Gas's hint and lens jump 40 px across and Lidar's hint jump too. The page now measures the room for every twin from its start (client/hints.ts), until the scene takes over, and the hints and buttons stay where they are drawn. A smoke job scrolls through the twins at 1100 and 1440 wide, waits at Storm and Lidar until their photographs have their trees, and fails if what moves inside the twins scores a layout shift of 0.02 or more: the build before the previous change scores 0.05 to 0.15. The commit (72e8004) went in with the message of an earlier version of the change; the next commit records what it does. Self-checked only. |
| Unreleased | 2026-12-25 | Website · the trees' credit no longer lifts the twins' panels | Storm and Lidar add a line to their sources once their photograph has its trees ("Trees: all 16,709 stand where a USGS laser survey found them"). Where that took the line onto another row, the panels above it rose as the reader watched: at 1440 by 900 Storm's answer moved 17 px, and at 1100 by 800 the page scored a layout shift of 0.16. Tried at every width from 320 to 1920 px, the credit moved Storm's panels at 194 of 201 widths and Lidar's at 127. The page is now built with the credit's place kept, unseen, in the line: as long as the credit, from the survey's own count of its trees, with the count's figures all as wide. Each place's `trees` now carries that count. Tried again at every pixel from 320 to 1920, nothing moves at any width. Pages read without scripts keep no room. Self-checked only. |
| Unreleased | 2026-12-25 | Website · the mono font is preloaded | Every page preloaded Inter but not JetBrains Mono, which the first screen of every page uses (the / key, the eyebrows, the figures). The browser asked for it only once its first layout found text that needed it, about 90 ms after Inter, and it arrived after that layout, so the page was laid out a second time (25 to 35 ms, nearly every box), and a fast phone on a slow network painted the fallback face first and swapped it. It is now preloaded with Inter: in traces of the home page at phone size it arrives with Inter, before the first layout, and the second layout is gone in three runs of three. Pages photographed as soon as they load are the same as before. Self-checked only. |
| Unreleased | 2026-12-25 UTC | BD-060 · [Rebuild the million-ticket report by day](docs/ticket-custody.md#reproduce-the-check) | The [reader](tests/e2e/gate-stream-01/check.py) regenerates the weights and dates from seed 60. It checks all 936 daily allocations, each year, both receipt cuts and the reasons for refusals. The [tests](tests/e2e/gate-stream-01/test_trace.py) move a microgram between days, replace both report digests and confirm the reader still detects the change. |
| Unreleased | 2026-12-25 UTC | BD-023 · [Find scenarios without step inventories](crates/fwaste-verify/tests/plan_check.rs) | The README now shows how to ask the offline verifier for the outstanding scenarios. It lists 42 of 46 after the additions for BD-240 and BD-241. |
| Unreleased | 2026-12-25 | Website · the leachate yard is built in steps | Fill and Gas built the leachate yard (its tank, the loading rack, the buried lines and the fence) in one step of their setup, 50 to 65 ms of a frame on a phone. It is now built in three steps (yarding()), the tank, the rack, then the rest, and makeYard() runs them at once; it comes out byte for byte as before, and the stepped-build test now builds yards too. Jumping to Fill and Gas at phone size, four runs of each build: a long frame with the yard in it in two runs before (68 and 60 ms), in none after. Photographs of both scenes are the same at phone size; at desktop size they differ only in the caption's timing and in how far the panels over the scene have settled, as one build's photographs taken a second apart do. Self-checked only. |
| Unreleased | 2026-12-24 | Website · the gas plant's flare and blower are built in steps | Gas and the hero landfill built the gas plant's flare and blower each in one go, inside a frame: the far ones in Gas's setup and the hero's yard, and in Gas, once it is live, the close ones a visitor can open. They are now built in steps between frames (flaring(), blowing()), and makeFlare() and makeBlowerSkid() run those steps at once; every object, matrix, vertex and material comes out byte for byte as before. A new test builds far and close ones side by side in steps and checks each against one built at once. Jumping to each scene at phone size: the hero's frames with its yard in them, 57 to 71 ms before, are gone (none over 35 ms has any of it); in Gas's first ten seconds, frames of 52 to 72 ms with the flare or blower in them, one to three a run before, came up once in three runs after (63 ms). Photographs of the hero and Gas at both sizes differ only as two photographs of one build do. Self-checked only. |
| Unreleased | 2026-12-24 | Website · the far rigs are built in steps | The hero landfill built its three far rigs, and Storm its three tankers and the trailer at the open step, each in one go (makeRig()), 40 to 70 ms on a phone at once. They are now built through the page's slow jobs, one after another, like the near rig: Storm keeps its still picture up until its tankers are there, and the rest of each scene is unchanged. Jumping to each scene at phone size, both builds alternating: Storm's first task 73 to 79 ms before, 49 and 52 after (twice it no longer made a long frame at all); the hero's frame with its fleet in it 70 and 88 ms before, and no frame over 35 ms with any of it after. Photographs of the hero and Storm at both sizes differ only as two photographs of one build do. Self-checked only. |
| Unreleased | 2026-12-24 | Website · a scene's canvas takes its size once | Every 3D scene's canvas changed size six times as it started, where two would do: fit() set its width and its height, then the renderer's setPixelRatio() sized it again at its first size, 300 by 150 times the ratio, before setSize() gave it the real one. Each change makes the canvas's drawing buffer anew, at up to 17 ms on a phone. The stage and the hero now size their renderer with setDrawingBufferSize(), the same end state in one step. Scrolling the page from top to bottom: canvas size changes 42 before, 14 after; the time in them 152 and 160 ms before, 68 and 39 after at phone size, 245 before and 64 after at desktop size. Photographs of the hero, Storm and Gas at both sizes are the same but for a caption's timing. Self-checked only. |
| Unreleased | 2026-12-24 | Website · the surveyed ground is smoothed with less repeated work, to the bit | finer() in figures/stage.ts smooths a square of samples onto one three or four times finer for the price map and Storm, and for every point worked out its column's weights again, in small arrays, through a closure per sample. The columns' weights and samples are now worked out once per column, and the sum taken in the same order. Every output is the same, bit for bit, on the price map's two surveys, Storm's grid and smaller squares (a new test checks it against the plain sum, and that the smoothing passes through each sample). Its first two calls in a fresh node took 8.8 ms at best against 23.4. Self-checked only. |
| Unreleased | 2026-12-24 | Website · Fill and Gas work out a new landfill's shape a frame before they build it | When Fill and Gas were handed a landfill, they ran their twin, worked out its shape (shapeOf(), 36 ms on a phone at load) and built its scene in one task. The shape is now worked out first, through Mound.prepare(), and the scene is built after the next frame, unless another landfill has come meanwhile; site() then finds the shape made. It costs one more run of the twin, a few milliseconds. Jumping to each scene four times at phone size, at a load of 280: Fill's task that builds the landfill took 105 to 113 ms before and 60 to 72 after, its longest frame a median of 114 ms before and 86 after; Gas's took 95 to 98 ms before and 55 to 56 in three runs after. Self-checked only. |
| Unreleased | 2026-12-24 | Website · what waits on a job finished late in a turn goes on after the next frame | The page's slow jobs (models/slowly.ts) run in turns between frames, and a job finished in a turn had what waited on it go on in the same task. On a phone a scene's renderer and first steps, 40 to 60 ms, came on top of a turn that had used its time, and made one long frame with it. A job finished more than 8 ms into a turn now has what waits on it go on after the next frame; one finished sooner goes on at once, as before. Jumping to each scene four times at phone size, at loads of 280 to 345: Fill's longest slow-job frame 68 to 89 ms before, 53 to 54 after, and its frames over 50 ms 4 to 8 before, 1 to 5 after; Gas's longest slow-job frame 106 to 114 ms before, 87 to 99 after. Self-checked only. |
| Unreleased | 2026-12-25 UTC | BD-016, BD-033 · [Read a forecast before and after revocation](tests/e2e/bd-016/test_logs.py) | The forecast checker rejected the registration read and accepted a retry with a different approval digest. Compare all 14 follow-up calls to the commands the CLI printed. Both reads must return FWASTE-REF-301 when repeated after revocation. The two scripts allow the configured worker wait before the test budget. |
| Unreleased | 2026-12-24 UTC | BD-020 · [Keep the terminal valuation refusal](crates/fwaste-sealer/tests/marks/mod.rs) | A wrong pin for a receipt named `landfill <west>` gave exit 8 and JSON `null`. The sealer now returns FWASTE-REF-605 and describes the public check when a path looks like a command placeholder. The original pin still replays the same receipt. |
| Unreleased | 2026-12-24 UTC | BD-023 · [Return an early trace refusal](tests/e2e/bd-027/test_trace.py) | An invalid action stopped the checker while its caller was still writing the transcript. The harness and caller could both block in a write. Prepare each input in a private temporary file and test an early duplicate followed by more than 256 KiB of steps. |
| Unreleased | 2026-12-24 UTC | BD-013, BD-032 · [Compare haul costs at the requested date](docs/haul-paths.md) | A June 29 query returned June 30 roads and July 1 prices. Restrict roads and path sets separately, check the same inputs during a preview and keep each suggested read under the caller's grant. The installed tour now carries the synthetic network. [The seven-command exercise](tests/e2e/bd-039/recount.py) follows the earlier refusal, reads the priced paths at midnight and retains original responses for a runner. |
| Unreleased | 2026-12-24 | Website · a scene's sky reflections are made in a task of their own | Each outdoor scene made the reflections of its sky (three.js's PMREM environment map) as it was put together, in the task that makes the renderer and the scene. They are now made in the next task, which compiled() waits for before the scene's shaders are made, as they depend on them. Jumping to each scene four times on each build, at loads of 220 to 260: Storm's first task took 95 to 112 ms against 120 to 135, its longest frame 105 to 118 ms against 126 to 138; the price map's 66 to 87 ms against 97 to 117, its longest frame 71 to 92 against 102 to 124; the reflections took 20 to 27 ms on their own. Gas showed no difference through the noise. Photographs of the hero, Storm, the price map and Gas with reduced motion differ only in a caption's timing. Self-checked only. |
| Unreleased | 2026-12-24 UTC | BD-241 · [Reopen large offline readers](tools/decision_checks/atlas_reader.py) | Git and the reader could both block writing into full pipes. Queue the entire list of object IDs before asking Git to return the contents. Compare 4,096 requested blobs against individual Git reads, including duplicates and order. |
| Unreleased | 2026-12-24 UTC | BD-236 · [Compare long-lived measurement scenarios](README.md#compare-measurements-before-seeing-the-results) | Large discount denominators could exhaust the search or replay window. Reuse the exact quote endpoints at a density cut and compare payoffs before rounding. Replay computes all endpoints independently in integer units. Test sub-cent ties and direct discounted values through year 200. The 100 ms deadline and no-purchase fallback stay in force. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Report the completed receipt export](README.md#follow-a-milestone-refusal) | A destination resembling a placeholder could leave a verified bundle and no response. Preserve the path in the result, give a human verification step for that case, and prefix option-like paths with `./` in verifier commands. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Keep the grant on units guidance](README.md#follow-a-milestone-refusal) | A mass-to-volume refusal could suggest opening the units guide anonymously. Withhold that command if the grant covers only conversion. Test the authorized read and a repeat after the issuer removes access. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Keep spelling corrections safe to follow](README.md#follow-a-milestone-refusal) | A misspelled receipt export could lose its preview flag. Check the corrected verb and the fallback listing separately under the original authority. Correct only the rejected word, retain file names and evidence IDs, and offer a preview for output commands. Test against a ledger and restricted grants. |
| Unreleased | 2026-12-24 UTC | BD-028 · [Distinguish a matrix record from an approved case](README.md#read-an-m1-matrix-result) | Replaying three stream calculations in an isolated test home showed why a matrix record cannot stand in for a selected run of the same case. Describe the two checks and their different commitments. |
| Unreleased | 2026-12-24 | Website · the landfill beside the console sets itself up over three frames | Its setup ran in one task: the renderer, the scene (its light, its waste's look, the room the offer is measured against, and the outline the offer fills), then the first resize. It now waits for a frame after the renderer and after the scene (`afterFrame()` in models/slowly.ts, which starting a figure uses too), the outline waits for the first step of the scene's build, and the room is measured when the first offer comes. Jumping to the scene six times on each build, from the jump until it was live: the longest frame 150 to 609 ms (median 163) before, 89 to 210 (median 107) after, with the trips' change of the same day; frames over 100 ms, median 3 before and 1 after; the scene live after 2.4 to 2.5 s in both. Photographs of the live scene differ between the builds no more than between two runs of one. Self-checked only. |
| Unreleased | 2026-12-24 | Website · the rigs' trips are laid out with less repeated work, to the bit | The three trips of the landfill beside the console are worked out as its code loads: each tries thirty swings, and for every one lays the road out again and pulls the trailer along it. pulled() worked out each point's kingpin twice and made small arrays at every step; lay() worked out each step's bend twice; and the first corner, which comes before the swing, was laid out for every swing. Each is now worked out once. Everything the trips give (their times, lines, slip and 33,104 poses) is the same, bit for bit, under node and bun; loading the code took about 30 ms less CPU in node, and the trips took 39 and 48 ms in Chrome against 55 and 62. Self-checked only. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Test the grant at the wire boundary](crates/fwaste-cli/tests/refusal_surface.rs) | Use the largest exact JSON integer for a valid expiry so the test reaches the authorization checks. A separate case supplies an out-of-range integer and checks that a malformed grant produces no listing command. |
| Unreleased | 2026-12-24 UTC | BD-023 · [Allow for the worker queue during a local trace](README.md#check-the-m0-assignment-table-and-ticket-trace) | An RCH wait left less than five minutes to compile the matrix. The three trace entry points now include the configured wait once per Cargo call. Direct runs with no wait configured retain the 30-minute limit. The registered runner deadline and transcript checks are unchanged. |
| Unreleased | 2026-12-24 UTC | BD-028 · [Check M1 coverage at the recorded commit](README.md#read-an-m1-matrix-result) | A single passing registration could turn the entire matrix green. Compare each run with K.5, list missing and unexpected IDs, preserve the individual records and flag the separate evidence still needed. The test checks a signed wet-mass and carbon result, a changed unit lock, and a failed row assigned to the wrong milestone. |
| Unreleased | 2026-12-24 UTC | BD-024 · [Distinguish missing units from a missing case](crates/xtask/tests/ka_register.rs) | Check both deletion paths for KA-WST-77. A missing unit summary identifies one locked part. Removing the full case identifies exactly two, revision text and units. |
| Unreleased | 2026-12-24 | Website · the landfill beside the console lays its ground in half the time, to the bit | The scene's ground is a mesh of 28,396 points on wide screens (13,674 on small ones), made in one build step. Each point asked the cell for its surface, which by itself works out how far in the point is five times, the crest three times and the liner twice, and then for those again; and it wrote its numbers through small arrays made for it alone. `spot()` in models/landfill-cell.ts now finds all four at once, sharing its arithmetic with base() and final(), and makeLand writes straight into its arrays and skips the lane distances that cannot be the nearest. In Chrome, makeLand went from 37 and 34 ms to 19 and 18. Every array of the ground is the same, bit for bit (one SHA-256 over all of them, at both steps, under node and bun), and a new test checks spot() against the four functions at 126,446 points. Self-checked only. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Keep the caller on a milestone refusal](README.md#follow-a-milestone-refusal) | All 193 later verbs could suggest a public listing even under a quarantined grant. Check the proposed read, keep the caller and time cut when permitted, and request the issuer or an independent rerun when needed. Exercise the published examples and follow every permitted listing with the actual CLI. |
| Unreleased | 2026-12-24 | Website · a figure's code and its start are two frames, not one | A figure's module ran and the figure started in the same task, since what follows an import runs before the browser can draw. For the landfill scene beside the console that made one frame of the module (53 to 59 ms) and its setup (62 to 80 ms, with the first resize after it): 150 to 175 ms in reader-pace scrolls, 244 to 251 ms on a jump to it. Each figure now starts after the next frame is drawn (or after 100 ms in a tab that isn't drawing), so the two fall in frames of their own: the scene's worst frame in two reader-pace scrolls went from 175 and 150 ms to 99 and 141, and on a jump from 244 and 251 ms to 150 and 129. Nothing drawn changes; a figure starts a frame later. Self-checked only. |
| Unreleased | 2026-12-24 | Website · the refusal card stays put while the page scrolls under a still mouse | The catalog's wall showed whichever refusal the mouse was over, so a reader who scrolled past it with the wheel, mouse resting on the wall, saw the card flick through the tiles that slid by. Chrome tells the page what is under the mouse after every turn of the wheel, and the first before the scroll itself is told, so the page now counts a wheel turn as scrolling too (`scrolling()` in models/slowly.ts) and the wall leaves its card alone for a moment after either. The tile under a mouse that has come to rest is shown as soon as the mouse moves, since the wall now listens for movement over a tile as well as entry into one. Paired scrolls of the home page at a reader's pace: layout shifts 7 and 7 (0.0178 and 0.0177) before, 1 and 0 (0.0001 and 0) after, the four on the wall gone. Self-checked only. |
| Unreleased | 2026-12-24 UTC | BD-024, BD-025 · [Run the stream cases and inspect the assignments](README.md#inspect-the-active-known-answers) | Run the wet mass and carbon accounts, the unweighed bills and the corrected ticket month against three locked fixtures. The matrix lists the active units and provider for each case, checks all four lettered rows, and keeps execution evidence separate. It has 19 declarations across 80 M1 cases. The local reader compares the worker's original output with its own checkout before retaining it. |
| Unreleased | 2026-12-24 UTC | BD-023 · [Bind a replay to its card](tests/e2e/bd-027/test_trace.py) | The replay takes its run ID from the independent card, checks the caller supplied the same ID and passes it as one option value. Ten damaged transcripts failed before they could emit any steps. |
| Unreleased | 2026-12-24 UTC | BD-023 · [Run the harness against a real receipt trace](tests/e2e/gate-verify-03/bd-023.sh) | One command runs the five CLI controls, the independent E124 calculation and ledger trace, then checks the exact transcript and 24 alterations. A nested step cannot donate its remedy to a successful reader or hide a preceding refusal. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Keep the inventory comparison runnable](tests/e2e/bd-240/test_kit.py) | The sparse build now includes the committed documentation. It checks for both files used by the atlas-count test before installing dependencies. |
| Unreleased | 2026-12-24 UTC | BD-240, BD-241 · [Run from a full checkout](tests/e2e/bd-240/rebuild.py) | The site script checks the original checkout and gives Bun a sparse copy of the same commit without the tracked research files. Both scripts reserve scratch paths for local diagnostics so the gate runner can check its combined output line by line. |
| Unreleased | 2026-12-24 | Website · a picked landfill's ground is built in half the time, to the bit | Gas and Fill build a new block of ground for every landfill picked, 16,000 to 50,000 spots (39,000 for the median landfill), in one task before the pick shows. Each spot asked the design how far in it is six times and where the haul road runs three times, and wrote its numbers through small arrays made for it alone. A design now gives all seven of a spot's parts in one call (`Shape.spot`), and the block writes them straight into place, its triangle list into an array of the size three would choose. Node, 21 landfills from 4 ha to 2.5 km²: 19.3 to 22.6 ms of CPU a block before, 8.9 to 13.4 after; in Chrome after a pick, at load 235 to 268, 32 and 39 ms before, 13 and 21 after. Every vertex, normal, level and index is the same, bit for bit: one digest of all of them is the same before and after on V8 and on JSC, and an array-by-array comparison with a 420-spot grid, where indices need 32 bits, finds none different. A new test checks `spot` against the seven functions it stands for at 18,605 points; checked outside the test at 880,000 points on V8 and JSC, none differ. Designs are unchanged: the 23-design digest is the same on both engines. Smoke test passes on the second run (the first timed out waiting on the packer figure's no-WebGL fallback, which this does not touch). |
| Unreleased | 2026-12-24 UTC | BD-240 · [Check the public rebuild](crates/fwaste-verify/src/e2e/scenarios/site.rs) | The offline reader checks the original captures, including the four federal digests, the native price, the two link scans and the browser coverage. The deployment comparison remains separate. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Rebuild both public maps](tests/e2e/bd-240/run.sh) | A second builder can check a separately selected kit, exercise missing and mismatched engines and run the native example alongside both local browser builds. The script keeps the original outputs and skips publishing. |
| Unreleased | 2026-12-24 UTC | BD-022 · [Test scenarios with one prerequisite](crates/fwaste-verify/tests/beads_audit/scenarios.rs) | Build the candidate from its own prerequisite. A separately signed record from another task still has to fail, even if the scenario requires only one prior result. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Recover an incomplete scenario capture](crates/fwaste-verify/examples/replay_steps.rs) | An incomplete run now tells the reviewer how to match the original step log and responses and when to rerun. The previous command required two ledger directories that a scenario capture did not supply. |
| Unreleased | 2026-12-24 UTC | BD-032 · [Preserve the tour's recovery instructions](crates/fwaste-cli/tests/robot_docs_bd032.rs) | The installed and checkout tests now check the same step format. Each step records the complete next action, the surface gate and the quoted arguments used by the CLI. |
| Unreleased | 2026-12-24 UTC | BD-241 · [Verify the private rollback](crates/fwaste-verify/src/e2e/scenarios/atlas.rs) | The offline verifier checks the ten original responses, compares the source and browser counts, and checks both readers and their retained snapshots after rollback. The runner still needs an approved registration. |
| Unreleased | 2026-12-24 UTC | BD-060 · [Check the return trip from each airspace factor](crates/fwaste-cli/tests/cli/airspace.rs) | Test all three definitions before and after the cover approval. Each follow-up must match the entire direct response at that cut. Only net apparent use gives a tonnage estimate. |
| Unreleased | 2026-12-24 UTC | BD-241 · [Rehearse an evaluator change](docs/us-waste-twin.md#rehearse-an-evaluator-change-and-roll-back) | Rebuild the old and new atlas from the same 14-view parent. Check all 16 input pins, compare the capacity reports before and after selection, and prove that the private copy can recover from a failed confirmation while keeping both editions. |
| Unreleased | 2026-12-24 | Website · a pick is drawn before the twins start on it | A landfill whose file the page already had (one picked before, or the one it opened on) went to the twins inside the click itself: Gas's whole hand-over ran in the click's handlers, 48 to 58 ms, before the pick could be drawn. `choose()` now waits for the next frame to be drawn before handing it over, at the cost of one frame. Re-picking a loaded landfill, measured with Event Timing: the click's handlers took 48 and 58 ms before, 1 ms after, the hand-over running in a task of its own after the frame. At load 158 every frame took 50 to 100 ms, so the click's time to the next frame did not measurably change (56 and 72 ms before, 56 and 80 after). Smoke test passes. |
| Unreleased | 2026-12-24 UTC | BD-033 · [Keep the caller on follow-up reads](crates/fwaste-cli/src/run/recovery.rs) | Follow-up commands for triage, site, source, travel, twin records and forecast receipts keep the same world, principal, mandate and applicable cutoff. This covers commands inside tasks too. A denied source use can lead to a permitted local rights check. [Card previews](docs/state-records.md#export-a-card) predict the redacted file and check the destination. Competing receipt exports now create each file exclusively. |
| Unreleased | 2026-12-24 UTC | BD-014 · [Review a survey before using it](docs/airspace.md#review-a-survey-before-using-it) | Both airspace commands check the original evidence on `--plan`. A failed review preserves the exit code and identifies visible disputed movements and unlinked records, including mass errors that cancel in the total. A successful review points to the actual read under the same grant, pin and cutoff. |
| Unreleased | 2026-12-24 | Website · a landfill's design in a third of the time, to the bit the same | Working out a landfill's shape took 36 to 40 ms of CPU on V8, in one go, whenever a twin met a landfill it had not seen: on its first, and on every pick, inside the frame that hands the pick over. Its volume sums now run over typed arrays; on the fine grid each spot's heights are split once into the part the last scale-up multiplies and the part it doesn't; the table of what lies under each level is ordered by a stable radix sort of the levels' bits instead of a sort that called back for each comparison; and the haul road no longer makes two arrays a call. Every number comes from the same operations in the same order: a digest of 23 designs (every field, every function sampled on a grid) is the same before and after, on V8 and on JavaScriptCore. 12 to 15 ms of CPU a design now, 2.7 times less. Screenshots of Gas, Fill and Storm differ only in the timing caption. Smoke test passes. |
| Unreleased | 2026-12-24 UTC | BD-033 · [Preview receipt exports](crates/fwaste-cli/src/export.rs) | Preview checks the committed prefix, names the destination and reports the head and counts without writing the bundle. Export repeats the checks and verifies the actual copy. A historical cut now stops both paths and points to a permitted replay. CLI tests retain complete actions and check every envelope against the wire and claim rules. |
| Unreleased | 2026-12-24 UTC | BD-241 · [Reopen a private atlas with its recorded reader](docs/us-waste-twin.md#reopen-with-the-approved-reader) | Verify an installed or retained snapshot with a separately selected local Git commit and saved receipt. Return a link to that exact edition. Recheck file identity and selection around verification and publication so a concurrent replacement can stop the switch. |
| Unreleased | 2026-12-24 | Website · the agent's session stays still while it replays | The session marked the commands still to come with the class `todo`, which is also the hint under every figure's heading. That rule's margin and type applied to them: the list grew 21 px when the replay began and shrank 5 px with each command, moving everything below. The session now marks them `waiting`. Measured each frame at 390 px: the list's height changed 5 times in a replay before, never after. The figure at rest is pixel for pixel the same. Smoke test passes. |
| Unreleased | 2026-12-24 UTC | BD-032 · [Run the installed CLI tour](README.md#try-two-decisions-with-just-the-installed-cli) | The tour now runs the E124 quote, reconciles three synthetic loads and checks the packaged W0 reference. It supplies both input files and their hashes. Saved copies use the same computations. Survey follow-ups keep the original authority and observation time. |
| Unreleased | 2026-12-24 UTC | BD-060 · [Trace airspace use to individual loads](docs/airspace.md#follow-placed-loads-back-to-the-scale) | Both survey commands can reconcile direct placements against scale tickets and parcel observations. A late cover approval changes the waste numerator and keeps every ton in the placement history. The commands preserve the cutoff on follow-up reads and refuse mismatched loads, duplicate zones and repeated survey IDs. |
| Unreleased | 2026-12-24 UTC | BD-240, BD-238 · [Rehearse both site builds](README.md#check-a-local-release) | At `11e9d97`, the level map and illustrated site each passed 29 offline Chrome checks and the 7,081-link scan. All 60 browser assets matched across builds. Only the imagery flags differed in the 894 site records. The extractor reproduced all four public files. Bun passed 396 tests in the isolated checkout. The one skipped geometry check passed separately against both the historical and current sources. All 37 native and WASI quote pairs agreed apart from the clock cut. The public decision module still differed. Both tasks await independent verification. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Check the selected aerial edition](web/src/release.ts) | A partial set with an allowed filename used to pass. Check the sorted names and bytes of the 1,464 illustrated inputs before writing a release and recheck each file when copying it. An explicit digest prevents an unintended fallback to the level map. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Check the code the pages load](web/src/site-proof.ts) | A replaced compactor worker and an unlisted JSON file both passed the local check. It now bundles the browser code again, checks the script and catalog links on the pages, compares the bytes of every worker and script chunk, and refuses extra files in `assets/` without printing their names. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Check the files behind the public pages](web/src/site-proof.ts) | A site with a missing font, share card and style sheet passed the standalone check. The builder now reads the fonts and licenses before writing, checks the Bun package selections and runs the installed Pagefind binary. The local check compares the copied files to their sources, rejects unlisted media and checks the index version. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Restore and replay the site’s machine](web/src/machine.ts) | A replacement script and a matching local record could pass the release check. Releases now require a separately selected script, module, flight table and build record. The builder reruns all six flights before writing pages. With no sibling checkout, restore a reviewed pair or replay the retained Cargo output through wasm-bindgen and Binaryen. The local report keeps the December 22 source receipt separate from the binary check. |
| Unreleased | 2026-12-24 | Website · a landfill's design made once | Gas and Space show the same landfill and each made its design, which takes 40 to 67 ms. `shapeOf()` now keeps the last six designs, so the second twin, and every scene drawn on the fixed opening landfill, takes the one already made. A shared design is frozen, so no twin can change it under another. A new test checks that a design asked for again is the same one, that it cannot be changed, and that another landfill gets its own. Profiling a pick with Space live: the design ran once, 63 ms, where it ran once for each twin. |
| Unreleased | 2026-12-24 | Website · a twin's first landfill in a task of its own | A twin built while the page was still took its first landfill in the same task: Gas's crew, scene and first landfill made one frame of 238 ms, and Storm's scene and first landfill one of 229. `follow()` now hands the first landfill over in the next task, so the page draws a frame between the two. Scrolling the whole page on a desktop, two alternating rounds at load 310 to 395: frames over 150 ms fell from 4 and 3 to 1 and 2, and none of those left is a twin setting itself up. Smoke test 29 of 29. |
| Unreleased | 2026-12-24 | Website · the gas plant built once | The blower skid, its pipes and the flare that Gas shows from a few hundred metres are the same at every landfill but for the height of the pad, yet they were built again for every landfill picked: 33 to 55 ms of the pick. They are now built in steps with the rest of Gas's crew, before the stage, and moved from one landfill to the next. Picking another landfill with Space live, two alternating rounds at load 185 to 220: `site()` took 149 and 155 ms against 181 and 205, the pick's task 188 and 201 ms against 227 and 257. Reduced-motion screenshots of Gas, before and after a pick, and of Space match the build before but for the caption. Smoke test 29 of 29. |
| Unreleased | 2026-12-24 UTC | BD-240, BD-238 · [Reproduce the decision build](web/src/wasm.ts) | Two remote workers produced identical decision modules before and after optimization. The optimized SHA-256 begins `80114ddeb961`. All 1,237 pricing profiles agreed with the earlier builds apart from their timestamps. The local release passed 29 offline browser checks. The public site still served a different decision module when checked. The external machine pair matched its digests and its source revision was unknown. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Distinguish a machine pair from its source revision](web/src/site-proof.ts) | Report the machine commit only for a recorded clean checkout and a full commit ID. Keep the recorded checkout status separate. A pair admitted by digest can still have unknown sources. |
| Unreleased | 2026-12-24 UTC | BD-238, BD-240 · [Check the same build record before comparing quotes](web/src/engines.ts) | A module with the right input digest and a missing compiler profile passed the quote preflight and failed the release check. Both now reject missing, altered or reordered profile arguments. A local preview can still read a source export without Git history. |
| Unreleased | 2026-12-24 UTC | BD-240 · [Keep worker paths out of the public decision module](web/src/engines.ts) | Trim paths during compilation and bind the Cargo release settings to the input digest. Report the ordered arguments in the build record and site check. Check the optimized bytes before replacing the module and again before release. Test a working module with an added path in a custom section, including the case where the program still returns the expected digest. |
| Unreleased | 2026-12-23 | Website · the twin in view takes a pick first | A landfill picked in any twin goes to the others one at a time, the twin nearest the middle of the screen first, and the page draws its frames between them. Before, every twin set itself up for the new landfill in one go: in three alternating rounds each with Storm, Space and Gas live, at load 240 to 330, the longest frame after a pick took 260 to 270 ms, and now 130 to 170 ms, with Gas, the twin picked in, done in the first of them |
| Unreleased | 2026-12-23 | Website · another landfill picked without a stall | Picking another landfill stopped the page for up to 1.2 s on the next frame of Gas, and again on going back to Space. The landfill's surface and the cut through its waste had that site's bench spacing, slopes, pit and floor written into their shaders, so each landfill needed shaders of its own, and they were made in the middle of a frame. Those numbers are now uniforms, with the same values to the centimetre (the drain pipes' edge to the decimetre), and the new block takes up the shaders before the old one lets them go, so none is made again. In alternating runs at load 150 to 220, the scenes drew the first frame after a pick in 18 to 28 ms, against 57 to 1,003 ms before, and going back to Space no longer took 559 ms in one frame. Screenshots of Gas, Space and Storm in reduced motion differ between the two builds no more than two runs of one build do. A test checks that five landfills' blocks have the same shader code and each its own dimensions |
| Unreleased | 2026-12-24 UTC | BD-238 · [Verify the displayed break-even years](crates/fwaste-verify/src/e2e/scenarios/quotes/amounts.rs) | Check the annuity, volume, offer and displaced contribution. Bound each discounted charge at half hundredths to check the displayed year, including the second density and thresholds outside the stated life range. Test eight altered quotes with matching quantity claims and digests. |
| Unreleased | 2026-12-24 UTC | BD-027, BD-028 · [Check the card and the receipt together](crates/fwaste-verify/src/e2e/scenarios/trace.rs) | Compare all three public card digests with the reviewed bytes, including when reading a signed log offline. Before signing, check the deterministic root against the exported journal head and require the complete three-receipt report with no expired or unattested payloads. |
| Unreleased | 2026-12-24 UTC | BD-238, BD-028 · [Verify each registered offer](crates/fwaste-verify/src/e2e/scenarios/quotes/amounts.rs) | The two consumers could agree on a different contract at the same price. Check the inputs for each case and independently discount the payments and displacement in integer units. Verify the three price boundaries, both net values and which lifetime thresholds separate a gain from a loss, even when the quantity claims and digests match the altered numbers. |
| Unreleased | 2026-12-24 UTC | BD-239, BD-028 · [Check paid-stop captures before signing](crates/fwaste-verify/src/e2e/scenarios/paid_stop.rs) | Reconstruct the five alternatives for each synthetic day. Compare the first blocked leg, truck weights, cell debits, external contribution and service count. Check the reopened journal census against each feasible route and the six original responses. The [negative controls](crates/fwaste-verify/tests/paid_stop/replay.rs) recompute both digests after changing the data. |
| Unreleased | 2026-12-24 UTC | BD-238 · [Present values on exact cents](crates/fwaste-cli/tests/quote_boundary.rs) | Discount the combined cash flows before rounding whenever they fit the checked rational representation. A one-cent advantage on 107 tons paid in one year at 7% is exactly $1.00. Compare rational halfway years before rounding the display to the nearest even hundredth. The [browser sweep](tests/e2e/bd-238/sweep.py) covers both sides of these boundaries. |
| Unreleased | 2026-12-24 UTC | BD-238 · [Break-even years near zero interest](tests/e2e/bd-238/sweep.py) | A one-year offer at $85 per ton could display a break-even life of zero years at a tiny positive rate. Preserve the contribution gap and average discount changes before taking logarithms. Compare the timing of payments before forming large powers, and use proven signs to keep subcent gains out of the loss range. |
| Unreleased | 2026-12-24 UTC | BD-016, BD-033 · [Export a sample forecast](crates/fwaste-cli/tests/cli/register.rs) | Verify that a registration grant refuses a receipt export with REF-301 and leaves the destination absent. Export with a separate grant and score both the original ledger and restored draws. |
| Unreleased | 2026-12-24 UTC | BD-030, BD-238 · [Check CLI examples](crates/fwaste-cli/tests/doc_commands.rs) | Bind commands in executable examples with the CLI parser. Preserve quoted quantities, flags before the verb and continued arguments. Check all 55 generated authorization and quote calls. The deliberate omission of a required profile must name the complete flag and argument in the registry. |
| Unreleased | 2026-12-24 UTC | BD-017 · [Admission checks](crates/xtask/tests/stack_admission.rs) | Read the Cargo manifest as a complete TOML document when assembling the clean checkout for the signed admission tests. |
| Unreleased | 2026-12-24 UTC | BD-238, BD-028 · [Compare CLI and browser quotes](tests/e2e/bd-238/run.sh) | Check both consumers on 37 profiles, including ties, missing approval and malformed input. Pin the WebAssembly build, relay the original native responses and compare each pair before signing. The [local replay](crates/fwaste-verify/examples/replay_steps.rs) can repeat the checks without a key. |
| Unreleased | 2026-12-24 UTC | BD-033, BD-084a, BD-016 · [Check the actual calls](tests/e2e/quote_steps.py) | Keep the first step of every CLI test, preserve quoted arguments and verify complete recovery actions. Check all 33 authorization calls and 22 quote calls, including the cases where a missing or repeated log line could hide a refusal. |
| Unreleased | 2026-12-24 UTC | BD-013, BD-033 · [Check quote amounts](README.md#check-the-amounts-on-a-quote) | Bind each E124 display to a quantity with a unit, quantum, basis, evidence and knowledge state. Separate profile assumptions and calculated amounts from rounded break-even years. Exercise the direct and prepared card and reject changed values or metadata. |
| Unreleased | 2026-12-24 UTC | BD-008, BD-022, BD-028 · [Audit a selected scenario](README.md#audit-a-quote-a-paid-stop-or-a-ticket-trace) | Match all 46 §57.21 tasks to their own commands. For BD-238, BD-239 and the earlier BD-027 trace, check the exact registration before launch and require the signed step sequence, ordered input manifest and verified prerequisite records on one build. List the 44 §57.21 tasks without reviewed step inventories. |
| Unreleased | 2026-12-24 UTC | BD-022 · [Recheck audit results](tests/e2e/gate-verify-02/test_audit.py) | Check the two required gates, both citation orders and the reason for each refusal. Replay the original outputs against nine alterations with fresh hashes, including a missing gate and a changed checkout. |
| Unreleased | 2026-12-24 UTC | BD-008, BD-022 · [Bootstrap evidence](crates/fwaste-verify/tests/beads_audit/bootstrap.rs) | Derive the eleven eligible tasks from the §57 dependencies and ADR-VER-05. Check the archived command, revision and step log against the manifest and the claiming task. Reject borrowed logs and unsigned filings even with a fresh manifest. Require runner records once the export shows both tools closed. |
| Unreleased | 2026-12-24 UTC | BD-028 · [Review steps before launch](crates/xtask/tests/gaterun/registrations.rs) | Show the ordered expectations in an end-to-end plan. Reject a task-specific registration that contains only another task's steps. Exercise the three script proposals and try to reuse approval after dropping the custody check. |
| Unreleased | 2026-12-24 UTC | BD-027 · [Receipt ancestry](crates/fwaste-verify/tests/gate_verify_01/links.rs) | Check each parent against the earlier occurrence and payload together in replay, recovery and offline verification. Reject invalid effect fields and regressing writer fences even with fresh roots and receipts. Use the journal's custody movement type for the website's four tickets. |
| Unreleased | 2026-12-24 UTC | BD-022 · [Closure audit](README.md#check-the-approved-runs-for-a-set-of-tasks) | Share the gate report's verified run history, withhold superseded and conflicting passes, and require one checkout, lock and toolchain per task. Check operator-approved runner plans across tasks with `--plans`. Exercise the CLI against signed test records in [seven steps](tests/e2e/gate-verify-02/bd-022.sh). |
| Unreleased | 2026-12-24 UTC | BD-239 · [Paid stop](tests/e2e/bd-239/replay.py) | Register six route comparisons and the custody step in advance. Reconcile full truckloads at placement, retry occurrences and verify exported receipts. Check the seven original outputs in order. A separate gate-opening test shows a lift move from loss to profit to infeasible in two minutes. |
| Unreleased | 2026-12-23 | Website · scenes out of sight stop drawing | A running scene draws every frame only while it is on the screen. Within 60 px of it, it still draws a frame on coming near and any frame asked of it, so it scrolls back in on the frame it left. On a wide screen the scenes above and below the centred one sat a pixel out of sight and drew every frame for nobody. With a section centred, the page's main thread fell from 726 to 581 ms a second on the Machine, 477 to 444 on Space, 216 to 171 on Gas and 299 to 145 on Lidar (load about 300). At a four times slower CPU, the quarter steps of the previous change had made the Machine go live later, because Storm kept drawing above it; it now goes live after a median 22 s, against 47.5 s before either change (three alternating rounds). Filmed scrolling away and back, Storm shows no one-frame jump in brightness |
| Unreleased | 2026-12-23 UTC | BD-027 · [Ticket to verified receipt](crates/fwaste-verify/tests/thin_trace.rs) | Journal the scale ticket, movement, load and cohort. Replay the linked evidence before debiting airspace. Exercise a valid receipt for a misplaced load. The [driver](tests/e2e/bd-027/check_trace.py) checks the original outputs and journal head and provides the nine steps for advance registration. The Node calculation reproduced the unchanged E124 card. |
| Unreleased | 2026-12-23 UTC | BD-060 · [Direct cell entries](docs/ticket-custody.md#which-load-entered-the-cell) | Match the weighed ticket, movement and load before counting a placement. Keep the receipt and placement dates separate. An approved change to cover can change waste-only mass while leaving total mass and gate treatment intact. Added tests for equal-weight swaps, opposite discrepancies, duplicate links and late approvals. |
| Unreleased | 2026-12-23 UTC | BD-020 · [Sealed terminal values](crates/fwaste-sealer/src/marks.rs) | Bind a private valuation to a drawn block, reconcile its signed allocations and publish only a salted commitment. Check the original pin on replay and refuse a mismatch with FWASTE-REF-605. Added [process and recovery checks](tests/e2e/gate-seal-01/marks.py). The installed verifier accepted a sample receipt and caught a one-byte change. The deployed account witness and timing comparison remain open. |
| Unreleased | 2026-12-23 UTC | BD-017 · [Runtime admission](crates/xtask/src/stack_use/record.rs) | Check both locks and the production runtime call. Resolve the four execution conditions only with a verified, preselected BD-017 record on a clean checkout. Both scripts now measure their commands and hash actual output. The [stable check](tests/e2e/gate-sub-stable-01/stable.py) inspects Cargo's dependency graphs and build artifacts. Independent qualification remains outstanding. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Flight](web/src/models/gulls.ts) and [compaction](web/src/figures/pack.test.ts) | Reuse fixed wing sections across the flock. Sampled geometry and transforms matched byte for byte. Give each of three compaction scenarios its own test and run only the lanes a comparison uses. Six flight checks and twelve compactor checks passed, including the original 8 ms frame limit. |
| Unreleased | 2026-12-23 | Website · scenes build in shorter turns | Work the page does between frames is cut where it ran longest in one turn, with the same results. The Machine catches up on its head start in quarter steps (the engine's state is the same bit for bit). The shadow pass that prepares a scene's shaders runs on a few megabytes of its geometry at a time, so the Machine's 189 shadow-casting things are no longer one 48–70 ms turn. The ground cover read from a photograph takes its last pass in parts and sorts as numbers (at 1,600 pixels a side that sort was 38 ms). A broadleaf grows a pass of its branches a turn, its light and leaves in parts, and the waste face's normals are made a few thousand triangles at a time. Trees, ground cover, normals and the Machine's state match the previous code exactly: all 50 species at three seeds and three levels of detail, 11 aerial photographs, and the scenes' depth materials found either way. In two alternating rounds at load 470–690 over Storm, Machine, Gas and the hero, turns over 16 ms fell from 267 and 252 to 51 and 60, and over 33 ms from 55 and 36 to 12 and 9. With reduced motion, frames 5 s after each scene starts differ from the previous build only as two runs of one build do |
| Unreleased | 2026-12-23 UTC | BD-028 · [Gate selection](crates/fwaste-verify/src/gates/candidate.rs) | Plan one registered run before launch and require the same digest at execution and offline verification. Bind the actual signing key, command registration, checkout, toolchain, lock and named inputs. A valid signature on a different run no longer suffices when the caller supplies the approved digest. |
| Unreleased | 2026-12-23 UTC | BD-028 · [Registered steps](crates/fwaste-verify/src/e2e/registered.rs) | Check the runner's full ordered task list and the actual stdout behind each log digest, including expected refusals. Recheck input paths, lock and registration before signing. A [two-step control](tests/e2e/gate-verify-01/registered.sh) exercises the CLI, harness and offline checker. Independent production registration remains open. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Site output](web/src/site-proof.ts) | Check the two pages' engine references, rendered ticket verdict and offer. Compare generated files with their inputs. An older build passed its link scan despite a broken ticket exercise. A separate read-only comparison found a different decision module on the public site. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Landfill search](web/src/client/sites.ts) | Normalize each site's searchable text once and sum its tonnage once per match. Invalidate renamed entries and rank by the current series. All 3,608 search results matched the prior order. Allow full-dataset and simulation checks to finish on a busy host, retaining the frame-time assertions. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Local site rehearsal](README.md#build-the-website) | Let the builder, link checker and local Chrome smoke use the same new OUT_DIR. Protect existing destinations. Copy only known assets and keep local page requests on the preview server. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Ticket verification](web/src/evidence.ts) | Write the journal v1 payload domain and UTF-8 byte lengths. The rebuilt verifier rejected even an untouched demonstration before this change. Show a finding only when it matches the edited object or receipts. Exercise all 68 slider and cover combinations and reject an unrelated journal error. |
| Unreleased | 2026-12-23 UTC | BD-014 · [Refusal templates](crates/fwaste-cli/tests/cli.rs) | Require a value for every supplied flag before exercising the printed commands. Check the remainder when binding pairs. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Federal extract](web/src/extract.ts) | Reproduce the four reviewed files without writing. Apply the map bounds once to the stored coordinates. Verify bytes before decoding, reject swapped inputs even under approved names and check all 16,999 displayed points. |
| Unreleased | 2026-12-23 UTC | BD-240 · [Decision engine rebuild](web/src/wasm.ts) | Include the source and toolchain digest in the compiled example. Ask the optimized module to confirm it before replacing the previous engine and again before release. Account for queue time and check a stale target, a different pricing rule and a forged record. |
| Unreleased | 2026-12-23 UTC | BD-014 · [Offline review](README.md#check-a-saved-response-or-draft-wording) | Check a saved response or draft text with the standalone verifier. Distinguish a valid refusal from a successful operation. Reject nested flag changes and prevent a copied JSON Schema label from hiding an unsupported claim. Preserve original byte offsets in typeset text. |
| Unreleased | 2026-12-23 UTC | BD-013 · [Claim recovery](README.md#follow-a-claim-refusal) | Bind follow-up commands to the store bytes, original cut and authority. Show missing fields, preserve both methods in a contradiction and trace shared evidence. Refuse duplicate identities and test absent rows against their applicability claim. |
| Unreleased | 2026-12-23 UTC | BD-014 · [Recovery commands](tests/e2e/gate-core-02/recovery.py) | Offer complete templates alongside the Appendix I shorthand and report the human-action ceiling. Route an unapproved quote to an authorized reviewer. Check actual remedies from an empty directory. |
| Unreleased | 2026-12-23 UTC | BD-050 · [Material releases](README.md#restore-the-w0-material-tables) | Apply both configured pins and the exact sidecar cap on every material read, including density conversion. Check the packaged reference separately and extract it only to a new directory after matching the pins. |
| Unreleased | 2026-12-23 UTC | BD-016 · [Forecast samples](README.md#register-and-check-a-sample-forecast) | Accept draws in a plan, bind their order and precision to the registration and check a landfill sample's actual range. Retain the draws on reopen and during cleanup. Check them in replay, restored backups and the offline verifier. Receipt exports omit uncommitted arrays. |
| Unreleased | 2026-12-23 UTC | BD-016 · [Historical forecast reads](tests/e2e/bd-016/logs.py) | Carry the observation cut through follow-up commands from the leaderboard, monitor, score preview and forecast detail. Keep unresolved or ambiguous observations on the triage list until the requested vintage has an answer. |
| Unreleased | 2026-12-23 UTC | BD-033 · [World and mandate checks](crates/fwaste-cli/tests/authz_cli.rs) | Check resolution commits before reading any files. Keep score previews read-only. Prepare a quote from the actual profile and return the decision, uncertainties and profile digest. Count only CLI process records in the end-to-end log. |
| Unreleased | 2026-12-23 UTC | BD-041 · [Filing identity](README.md#read-a-facility-from-the-public-capture) | Check every disposal row against its reporter, vintage and tier. Bind the extracted pair to a checksum and expose missing years. Preserve conflicting totals in stable order and keep them out of point benchmarks. The [Texas replay](tests/e2e/gate-twin-07/filings.py) checks individual signed balances and plants a permit swap that preserves the median. |
| Unreleased | 2026-12-23 UTC | BD-001 · [Recover the federal index](README.md#rebuild-the-federal-index-from-a-restored-mirror) | Rebuild the index through the native mirror without reopening the capture archives. Verify all 98 response identities and both digests on each file. The restored store reproduced the archive index byte for byte. The full replay now checks the counts-only store, the second before admission and the complete release. |
| Unreleased | 2026-12-23 | Website · shadows that don't stall a scene's first frames | three.js compiles the shaders that draw shadows only when it first draws one, and the page waits there until they are linked. `compiled()` (now in `src/models/shaders.ts`) also prepares those. It runs the shadow pass once without drawing or clearing anything, to see which depth materials it uses and in what states, compiles each of them into a shadow map without fog, and waits for them like the scene's own shaders. Hidden things are included, as three.js's own compile includes them. Storm's trees, turf and yard machines, and the mound's trees, are now prepared before they join a live scene rather than at their first frame. In profiles of each scene at load 460–580, the shadow pass's waits fell from 20–255 ms per scene (none in the atlas) to none in all eight, and the scene shaders' waits from 0–83 ms to 0–22 ms. With reduced motion, frames of the seven poster scenes 5 s after they start differ from the previous build only as much as two runs of the same build do |
| Unreleased | 2026-12-23 UTC | BD-240 · [Site release checks](web/src/engines.ts) | An export with no revision could claim committed source. Compare the decision engine's inputs before and after compilation and against Git. Check the separate machine pair by digest. Use the configured FrankenSim tree for the build and the geometry comparison. Check the four federal files and aerial inventory before replacing output. Avoid quoting malformed extract contents. Run each build with one remote job. Let the flare reach its exact gas flow and check its displayed heat once steady. On slow machines, pause autoplay and honor an explicit Play click on all six timelines. Set the replay command to the quote time. Render changing advice and costs as text. Check both approved and refused downloads in Chrome. No site was published. |
| Unreleased | 2026-12-23 UTC | BD-023 · [Masked refusals](tests/e2e/gate-verify-03/check.py) | A shell pipeline could turn a real refusal into a passing step. Check the process status against the reported exit and success flag. Require five distinct controls and match the piped refusal to the direct one. The installed CLI passed all five controls. The diagnostic preserves the child's actual status and recovery advice. |
| Unreleased | 2026-12-23 UTC | BD-022 · [Milestone evidence](crates/fwaste-verify/src/gates/status.rs) | Show §55.3 deadlines beside the §51 schedule. Require a distinct signed run at each deadline and one checkout, toolchain and dependency lock. Retain superseded records and withhold credit on a later failure or a conflicting tie. Test both readers on the same signed inputs. Select commands from the immutable runner registrations and reject empty programs or embedded NULs. Combined native checks passed the gate, refusal, paid-stop and quote tests. The forecast interval test needed both tails. Proving a complete history and each task's required evidence remains open. The [review](planning/reviews/REALITY_CHECK_2026-12-18.md#how-late-could-extra-help-arrive) checks four schedules against 126 blocking tasks and traces 1,125 filings after restoring all 303 responses. Check reporter and vintage before combining copied arrays in the README example. |
| Unreleased | 2026-12-23 UTC | BD-016 · [Forecast comparisons](tests/e2e/bd-016/run.sh) | Compare the same unique observations in the leaderboard and monitor. Keep the reasons for missing pairs. Check publication and retrieval at a historical cut. Carry authority references into the next command and require a new plan when a reviewed input or grant changes. A monitor reports the required response to a breach. Applying it to claims remains open. Documented which inputs the refusal catalog leaves to the caller for BD-014. Source commits `d1eaec0` and `5925c44`. |
| Unreleased | 2026-12-23 | BD-240 · engines that say what they were built from | `bun run wasm` now writes `engine/engine.json`, with the decision engine's digest and the digest of each of the 65 FrankenWaste files it compiles. That covers the site_engine example, its path-dependency crates, the three `fwaste-cli` files it takes by `#[path]`, its include_str! files, and the workspace manifest and lock. `bun run physics` writes `engine/landfill.json` for the machine engine's script and module, with FrankenSim's revision. The site build names a replaced engine, a source changed since the engine was built, a crossed script and module, or a missing record, each with the command that fixes it. A release build (`FWASTE_RELEASE=1`, now part of `bun run deploy`) stops on any of these and also refuses sources with uncommitted changes. The machine engine in use was admitted by digest, with its unrecorded FrankenSim revision noted. BD-240 stays open for the rest of its rebuild account |
| Unreleased | 2026-12-22 | Website · one queue for background work | Scene building, tree growing, ground covering and the Machine's catch-up now share a single queue with a single time budget per frame, taken from the browser's idle time. Before, each job yielded on its own, and the browser ran several of them back to back before it drew the next frame. In the 4 s after a full scroll of the home page, frames over 50 ms fell from 15–26 to 3–5 (four runs of each build). A scene waiting behind its still picture ticks ten times a second instead of every frame, so the page gets long idle spells to build it in: jumping straight to the Machine, it goes live in 2.7–2.9 s instead of 3.5 s. New unit tests cover the queue: values and errors returned, turn-taking, and jobs that start jobs |
| Unreleased | 2026-12-23 UTC | BD-238 · [Profitable cent](tests/e2e/bd-238/run.sh) | Report the first nonnegative price separately from a profitable counter and the highest strict loss. Check the offered price again at both edges, including exact ties under discounting. The shared quote, dial and price map use the same Rust thresholds. The receipt for a clean independent replay remains outstanding. Source commits `31dc900`, `81ebd45`, `9a6ff6d`, `9ac6c2d` and `c13413d`. |
| Unreleased | 2026-12-22 | Website · smoother scrolling | Scrolling the home page at 900 px/s with a 1440×900 window: frames over 50 ms fell from 33 to 14 while scrolling, the excess over 16.7 ms from 5268 to 1641 ms, and layout shift from 0.26 to 0.0075. Shaders are started, then waited on with a fence, before anything draws with them (scenes, tree and waste pictures), and three.js no longer reads back every shader's log. Deferrable work (scene building, tree growing, site set-up) waits for the scroll to stop. A canvas is redrawn as soon as it is resized, so it never shows blank. A scene's still picture now stays fully opaque until the scene has faded in over it, which removes the darker band halfway through the fade. The session replay keeps its height while typing. The smoke check now also fails on WebGL's invalid-program warning |
| Unreleased | 2026-12-23 UTC | BD-239 · [Paid stop](tests/e2e/bd-239/insertion.py) | Enumerated both stop orders and dump positions with exact mass and payment. An extra 0.001 st changes the gain on a $38 lift to a loss. The six synthetic steps and ten tests passed. Added a native custody and journal retry test. Remote capacity blocked that test, so no gate credit is claimed. |
| Unreleased | 2026-12-23 UTC | BD-008 · [Plan reader](planning/reviews/REALITY_CHECK_2026-12-18.md#december-23-verification-record) | A build of the revised plan caught a repository link under the reader’s chapter URL. Linked to the public review from the template. The assembler now reads each part once and closes its files, removing 29 warnings with identical output. The new build checked 74 entries, 7,081 internal references and the Markdown download. |
| Unreleased | 2026-12-23 UTC | BD-241 · [Atlas booking replay](docs/us-waste-twin.md#reopen-with-the-approved-reader) | Documented how to verify the installed selection with a separately trusted reader after an evaluator change. Reproduced a race in the Chrome check and waited for the booking table to render. The check compares each trip with the source schedule through a reopen, a day off and an interruption. The staged candidate passed. No installation changed. |
| Unreleased | 2026-12-23 UTC | BD-008, BD-010a · [Decision readiness](planning/reviews/REALITY_CHECK_2026-12-18.md) | Replayed the five journeys and identified errors in quote guidance, forecast comparison and the treatment of opening cash. Assigned the first profitable cent, a second dump and both release checks to BD-238–242. Strengthened early gate and scenario checks across 223 tasks. Clarified what the unsent field request can offer. No milestone was certified. |
| Unreleased | 2026-12-22 | BD-043 · RDRS on real exports | The California RDRS reader in `fwaste-mirror` ran over CalRecycle's three report-3 exports (2019, 2023, 2025) without a network, and matched an independent tally on disposal tons, reuse tons and quarters reported for every facility-year: 133, 127 and 123 of them. The exports stay local; the bead records counts only. BD-043 stays open for its known answers and cards |
| Unreleased | 2026-12-22 | Website · the Machine's waste in section | The block under the compactor shows its earlier days as rolled layers about a foot thick, each a patchwork of loads a dozer spread as wedges, with the evening's cover over every seven: six inches by rule ([40 CFR 258.21](https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-C/section-258.21)), ragged where wheels and drums broke it. It was an even speckle with pale pencil lines. The test that holds the model to FrankenSim's machine follows that machine into FrankenSim's crates |
| Unreleased | 2026-12-22 | Website · ground up close | Space's liner view shows clay as it is packed: 6-inch lifts of clods no wider than 3 inches, with gravel no wider than 1 ([Minnesota's guidance on soil construction](https://www.pca.state.mn.us/sites/default/files/w-sw5-07.pdf)), over thin-bedded shale with short joints. Beside the flare, new grass comes up in clumps through straw, the rock channels hold broken stone of mixed sizes, and the ditch wears the same grass as the slope. The leachate tank's containment floor no longer flickers against the gravel, and its test now measures the room above that floor. Storm's share card shows the rained-on cell up close, as its recipe asks. `LANES=2 bun run smoke` runs the browser checks two pages at a time on a busy machine |
| Unreleased | 2026-12-22 | BD-231 · [Texas comparison](README.md#review-texas-discrepancies-beside-the-ranked-queue) | Check all 22,100 Texas triples by counting overlaps for whole groups of pairs. Keep the first winner in ID order, count every tie and confirm reach by direct edge membership. Compare the result with exhaustive edge unions on cohorts up to the 25,000-subset limit. |
| Unreleased | 2026-12-22 | BD-236 · [Check saved measurements](README.md#check-a-saved-comparison-and-interpret-readings) | Reconstruct possible lifetimes and bias from each report, check every subset and inspect one or two readings without changing the original comparison. Keep density bands separate and show when a lower value can only be approached. Contradictory readings return both sets. |
| Unreleased | 2026-12-22 | BD-231, BD-236 · [Measurement replay](README.md#compare-measurements-before-seeing-the-results) | Keep the quote when the measurement search runs out of time, states or report cells. A pinned replay now refuses an incomplete result even when its digest matches. Compare exact payoff ranks across shared reports, then charge costs in the original amounts. On macOS the replay can record and apply `taskpolicy -a` to timed children without extending the deadline. |
| Unreleased | 2026-12-22 | Website · buried waste | The opening landfill's cut shows how its waste was laid down. Each lift is made of thin layers that lean at the working face's 3:1 slope, and every layer is a patchwork of loads. Layers are about a foot thick, half the two feet that [Indiana's landfill rule](https://regulations.justia.com/states/indiana/title-329/article-10/rule-28/section-18) allows before rolling. Before, soft dark clouds crossed the lifts |
| Unreleased | 2026-12-22 | Website · waste and grass | The open waste and the grass now match USDA aerial photographs of real landfills. On the opening landfill the waste was 0.55 times as bright as the soil around it; two photographed faces measure 1.1 and 1.7 times, and it is now 0.98. Its surface no longer breaks into shingle-like facets. Grass on the finished slopes varies about as much as on eight real slopes, at every scale from under 5 m to 40 m, and is less yellow. Weeds come up through the interim cover in clumps. Space's poster and share card show the landfill in 2023 with its working face open, in place of the bare deck after closure |
| Unreleased | 2026-12-22 | BD-231 · [Atlas recovery](docs/us-waste-twin.md#restore-an-unconfirmed-upgrade) | Show the archive warning only on staged and saved copies of the two capacity pages. Check the warning separately from the input digest. If a new installation fails its checks, verify both snapshots and return to the last confirmed bookmark without losing either receipt. |
| Unreleased | 2026-12-22 | BD-231 · [Capacity replay](docs/us-waste-twin.md#check-the-two-capacity-pages) | Save the exact source and Chrome results behind each step digest. Check study pins, review lists, assignments, fleet schedules and closures. Compare the installed report with the tested candidate before confirming the bookmark. [Trace a result](README.md#trace-a-result) through the private atlas, CLI or public site. |
| Unreleased | 2026-12-22 | BD-231 · [Texas replay](README.md#review-texas-discrepancies-beside-the-ranked-queue) | Lower the standalone search budget to reproduce a timeout. On exhaustion the command withholds its recommendation and gives a retry action. A pinned replay distinguishes an incomplete calculation from a wrong digest, even though both exit 8. |
| Unreleased | 2026-12-22 | Website · measured trees | The woods in Storm and Lidar are the real ones where a USGS laser survey has been read: each tree stands where the survey found it, at its measured height and with a crown as wide as its own, and the line under the scene says how many. Street trees, orchards, live oaks and windbreaks are there too, and nothing stands where the laser measured a crop. That is 58 landfills so far. The rest keep the woods that their photograph shows. Fixed: the photograph and the ground of every landfill in Storm held more land from north to south than they were drawn over, 35% more in New York, so hills stood too steep and shapes were squashed. Both now cover the square they are drawn on, to the metre, and a test holds the drawn ground against the terrain the engine drains. Flat fields are no longer drawn as ponds, bare soil keeps its own color instead of turning mauve, and an empty leachate tank looks empty. No figure changes: the engine's terrain was right |
| Unreleased | 2026-12-22 | BD-231 · [Truck shifts](docs/intake-truck-shifts.md) | Test a fixed intake allocation against trucks, loaders, bay appointments and shift limits. Follow the daily backlog, cancel or rebook a disrupted day and check which origin loses when both fleets grow. Replay all 5,238 hypothetical fleet schedules and audit individual trips. These experiments stay in the sixteen-view local atlas and leave the review queue unchanged. |
| Unreleased | 2026-12-22 | BD-231 · [Offline atlas](docs/us-waste-twin.md#add-the-capacity-studies) | Inspect all 1,326 Texas pairs and trace 191 reporters to the captured rows. Replay assignments and withdrawals at two interrupted landfills, then compare each starting year with later filings. Bind both views to the same 16-view edition, refuse stale links and retain the prior evidence by digest. |
| Unreleased | 2026-12-22 | BD-043 · California tonnage | `fwaste-mirror twin-parse-ca --rdrs` asked for a table of our own invention, keyed by a SWIS number that CalRecycle's quarterly report does not give. It now reads that report (RDRS report 3, by quarter, saved as CSV) under its own column names and keys each facility by its RDRS number. Waste disposed of and material put to use as cover, in roads or on slopes are added up apart. An empty quarter is not a zero, and the answer says how many quarters a year's disposal rests on. A material stream it does not know refuses the table |
| Unreleased | 2026-12-22 | BD-043 · California records | `fwaste-mirror twin-parse-ca` refused CalRecycle's real site-activity export at its first row, because most of its rows give no remaining capacity. It now reads that export under the state's own column names and keeps the disposal activities, each on its own. A capacity counts only in cubic yards: a row with none, with no unit or with a rate stays, without a capacity, and says why. It also carries the day the capacity was measured, and a card dates the figure to that year instead of the export's. A closing year past 2200 is left out with REF-905's reason. Every failing `fwaste-mirror` answer now says what to do next |
| Unreleased | 2026-12-22 | BD-043 · Texas records | `fwaste-mirror twin-parse-tx` asked for a table no one publishes: it wanted an owner, a point and a figure for the years left on every row, under column names of its own. It now reads the table cut from the state's AS-187 report and facility list, takes the fiscal year from its tonnage column, and keeps a row's figures when the list gives it no point or one outside Texas, saying which. A longitude without its minus sign is reported and never mended. Repeated permits, unknown match kinds and short rows refuse the table |
| Unreleased | 2026-12-22 | BD-231 · [Capacity review](docs/capacity-review.md) and [intake interruptions](docs/intake-interruptions.md) | Trace 191 reporters through two state comparisons and test a single reported conversion without reranking the native queue. Give two interrupted origins a common pool of receivers, check each allocation and repeat after a receiver declines. Compare 916 single interruptions and 830 pairs against three hypothetical supply limits, with a retrospective test against 2010–23 filings. |
| Unreleased | 2026-12-22 | Website · woods from the air | The forests in Storm and Lidar are as light and as dark as the aerial photograph shows, stand by stand. Before, every tree of a kind had one brightness give or take a tenth, while stands in the photographs differ by about a third. The widest crowns are planted first and younger, shorter trees fill the gaps they leave, and more of the photograph's green and yellow comes through. A tree one goes up to keeps the color, the turn and the width it had from afar. The woods in Space, Gas and Quote vary from tree to tree by as much |
| Unreleased | 2026-12-22 | Website · Space, Gas, Quote | Three chapters open up close. Space goes down to the first loads: a 1.5 mm HDPE liner on packed clay, the cushion, washed stone, a perforated drain with its trickle of leachate and the filter over it, each step laid bare, with the waste of each year on top and a staff to read it by. The oldest year thins as the others go on it, by the engine's own settling. In a landfill whose first loads went in beyond the drain, the label names the first year that lies over it. Gas goes up to the flare and the blower, and twice the gas makes twice the heat. Quote stands beside a trailer as its walking floor empties it, ton by ton. The trees lean and rock in a turbulent wind worked out in FrankenSim, each at the pace its own height, girth and wood give it. With a tree's own weight counted, fifteen of the nineteen conifers rock within 15% of the pace foresters measured, not the sixteen given below. Scenes load in short steps, so the page keeps scrolling while they do. On a slow machine a scene still comes to rest, and now moves again when someone goes up close: the trailer in Quote used to stand still at 22 tons there. The words over a scene stay readable where the ground behind them is pale, and the share cards for Storm, Gas and Quote are taken up close |
| Unreleased | 2026-12-22 | BD-032 · Help | `fwaste --help` opens the tour, and `fwaste <command> --help`, `-h` or `fwaste help <command>` opens that command's input schema and example. Before, the flag was a usage error with nowhere to go next. Nothing else on such a line runs, a group lists what may follow, and a mistyped word still gets its suggestion |
| Unreleased | 2026-12-22 | BD-227 · [Check a native F3 verdict](README.md#replay-the-decision-examples) | Replay a complete mirror report against its 20 markets. See the reversed pairs and exact bounds behind the decision. The reader checks separation ties, the fallback digest and the outputs that must be withdrawn. In the example the registered upper bound is 3/58, above 5%. The optional exact calculation gives 1/20 without changing the verdict. The installed-binary script checks 226 row orders and refusal recovery. |
| Unreleased | 2026-12-22 | BD-230 · [Exact bootstrap counts](README.md#replay-the-decision-examples) | Count the draws of markets outside any reversal once and interleave them with draws of the affected markets. Both 20-market examples keep all 6,705 histogram bins and the independent check. Tests count partial draws to verify the exact point where the state limit stops the calculation. The five-second limit and the registered 200 draws are unchanged. |
| Unreleased | 2026-12-22 | BD-231 · [Cost of a lifetime measurement](README.md#review-texas-discrepancies-beside-the-ranked-queue) | Compare the reduction in worst-case regret with both ends of the task's cost range before rounding to cents. For a new scenario and a reopened queue, show the net interval and delay separately while preserving the gross value and rank. A tie gives no gain. The comparison authorizes no purchase. |
| Unreleased | 2026-12-22 | BD-231 · [Texas review beside the native queue](README.md#review-texas-discrepancies-beside-the-ranked-queue) | Run the mirror on a full queue or a worked scenario and verify every rank. Count each Texas disagreement once and retain all 191 reporters. A timeout or unequal costs withdraw the optional choice. The checker still verifies the supplied cover and keeps the original ranking intact. An acceptance task can use the regret interval from a checked E124 simulation quote. The BD-232 and BD-234 scripts exercise refusal and recovery. |
| Unreleased | 2026-12-22 | BD-014 · Refusals | A refusal's registered next command can belong to a later milestone: `mandate show` for REF-301, `accept screen` for REF-808, `airspace survey-ingest` for REF-114, `field quarantine show` for REF-254. The command still comes first, as the registry has it, and the line after it now says that this build does not run it yet and which milestone brings it. A test holds all 80 codes to that |
| Unreleased | 2026-12-22 | BD-039, BD-038 · [`fwaste airspace`](docs/airspace.md), [`geo` and `market`](docs/haul-paths.md), [`twin forecast register`](docs/state-records.md) | Eight more commands run. `airspace auf` and `airspace status` read two surveys of a landfill and give the three utilization factors, each from its own volume, and the room left where waste may go, zone by zone. `geo snapshot list` and `show`, `geo time`, `market paths` and `market catchment show` read a dated travel snapshot and the paths worked on it: each path's minutes, its delivered cost and what stops it. A path the law forbids has a reason and no price, and paths worked on an older snapshot are refused even when no distance changed. `twin forecast register` files a forecast about one landfill once, however often the command is sent. Every range is exact and printed outward. `tests/e2e/bd-039/recount.py` works the answers again in fractions on worked and random files, and the command's own tests run it. Every command registered for M0 is now built |
| Unreleased | 2026-12-22 | BD-038 · [`fwaste twin card export`](docs/state-records.md) | An exported card's federal section now carries the filing's basis, evidence and knowledge state, so its amounts can be read away from the program that wrote them. `site show` and the export build that record in one place. The verb list and grammar tests match the commands that are built, which mends three tests that have failed on main since the export landed. `tests/e2e/bd-038/links.py` recounts every link between the two federal registers from the pinned index, with 50-digit distances of its own, and holds a binary to the result. |
| Unreleased | 2026-12-22 | Website · 02 Machine | A 56-tonne landfill compactor rolls fresh waste, and all of it is worked out: engine, converter, gears, open differentials, articulated frame, forty tips on each drum and every ten-centimeter column of waste under them, 240 times a second in the visitor's browser. Open it up and the pistons, clutch packs, gear train and planetary drives turn at the speeds the physics gives them, while the waste shows how tight it is. Set the layer, the slope, the day's tons and the hours, and a worker rolls eight passes over a new lane to say how many are worth making |
| Unreleased | 2026-12-22 | Website · Quote, Gas | The trailers in the Quote scene empty over a simulated walking floor: three groups of slats draw back under the load one after another, then carry it out together, in the 5 min 54 s the pump, cylinders and friction give. Its gulls beat and glide the way a lifting-line model of their wings says holds their speed for the least power. The flares in Quote and Gas burn at 1,600 °F with the flame length, damper opening and gas speed of a combustion model. Every scene's still picture and share card shows the new models |
| Unreleased | 2026-12-22 | Website · Storm, beside the tank | The field around the leachate tank is grass, gravel and earth, told apart from the air photo and drawn at their own grain. Some tens of thousands of tufts stand where the photo shows turf, in the color it has there, and stop at the road, the tank's walls and the cell. Borders the photo blurs over three meters are ragged and sharp again, and shadows cast by trees that no longer stand are gone. Trees at the edge of the cell no longer take the color of the bare earth under them |
| Unreleased | 2026-12-22 | Website · Every scene with trees | Fifty species stand in the woods, each with its own leaves, bark, crown and size, and the ones around a landfill are those that grow in its region: maples, hemlocks and white pines in New York, Douglas-firs in Oregon, mesquite and juniper in the dry West. The thousands of far trees in Storm and Lidar are photographs of those same models, taken on the visitor's own graphics card from 64 directions, with their depth and shape kept so they catch the sun and cast shadows. Storm's wood is as thick as the canopy in the air photo. Leaves and bark are painted in background workers, so the page stays responsive while they grow. Sixteen of the nineteen conifers sway within 15% of a published regression on 602 measured trees; pinyon, western hemlock and pond cypress do not |
| Unreleased | 2026-12-22 | Website · Storm, Space and Quote | The compactors drive as the real machine does: they bend at the hitch, no wheel ever slides, and the outer wheels roll farther than the inner ones in a turn. Storm's cell stands in lifts with a bench at each, daily cells and soil cover between them, and a compactor and trailer at work on the open part. In Space the crew leaves once the landfill is full. |
| Unreleased | 2026-12-22 | Website · Space and Gas | The empty lot beside the landfill is a working yard. A tanker comes in off the perimeter road, swings wide of each corner the way a trailer makes it, stops with its hatch under the loading arm, loads leachate from a bolted steel tank inside its containment wall, and drives off. The flare and blowers stand behind a chain-link fence. The haul road now comes out exactly level with the deck, and the deck is lit evenly where no face is open. |
| Unreleased | 2026-12-22 | Website · Space and Gas | The landfill in both scenes drains the way a graded one does. Every bench has a swale cut into it against the slope behind, rock channels take the swales' water down the side, and each channel falls all the way to the ditch. The channels are drawn stone by stone, the grass by mowing pass and by how wet each spot is, and the working deck shows the dozer's passes. |
| Unreleased | 2026-12-22 | BD-038 · [`fwaste twin card export`](docs/state-records.md) | Save one landfill's federal record as a file of its own. It names each state release it left out, that release's notice and the kinds of field withheld, and gives none of the state's figures. The file is written whole or not at all, and only an export of the same site is ever replaced. The website lists the command under "Find a facility". |
| Unreleased | 2026-12-22 | Website · [The country in relief](README.md#build-the-website) | Stand the first scene's columns on the real United States instead of a flat slab: USGS 3DEP heights drawn 18 times over, NASA Blue Marble color, Census outlines, a coast cut down to rock, and each landfill at its own elevation with its shadow on the land. `bun src/nation.ts` makes the four files it loads, which stay out of git with the other aerial files; without them the page draws the level map as before. Name the three sources under the scene. Redraw its still pictures and the home share card, and let `bun src/stills.ts posters/atlas` redraw one scene's. |
| Unreleased | 2026-12-22 | Website · [Solid trees, and labels off the landfill on phones](README.md#build-the-website) | Draw the treetops in the space, gas and offer scenes with the canvas's own smoothing: at a distance they broke up into a grid of dots. On phones and tablets, stand the offer scene's two labels above and below the block, where they had covered the space they name. |
| Unreleased | 2026-12-22 | Website · [A deck that shows how it was filled](README.md#build-the-website) | Color the open top of the landfill by when each part was covered, worked out from where the face stands, how wide it is and the tonnes the site files a year: damp soil behind the face, paler lanes beyond, weeds on last year's lift. It was random patches of brown before. Give the trucks a turning pad where they turn, and light the gas scene so its wells and grass can be read. |
| Unreleased | 2026-12-22 | BD-086b · [Round trips between rain and haulage](docs/hourly-precipitation.md#check-observations-bookings-and-the-browser) | Wait for the destination study to load before reading its controls in Chrome. Check the edition and input digest in both directions for open treatment and a dated shutdown. |
| Unreleased | 2026-12-22 | Website · [Scenes arrive finished](README.md#build-the-website) | Keep a scene's still picture up until its photograph, trees and shaders are ready, so nobody sees bare ground. Paint the trees a few milliseconds at a time and start one scene at a time, nearest first: on a busy Mac the storm scene is up in 1.4 seconds instead of 9, and its longest freeze falls from 5.1 seconds to about 0.6. |
| Unreleased | 2026-12-22 | Website · [Labels stay clear of the controls](README.md#build-the-website) | Slide a scene's labels sideways so they keep off the control panel, the outcome panel and each other, and hide one only while it has no room. Measured in every frame for five seconds on the storm, space, gas and lidar scenes at seven widths from 390 to 1920 pixels. Give the nine newest commands a place on the page, which had stopped the site from building. |
| Unreleased | 2026-12-22 | BD-086b · [Check the open outlet first](docs/hourly-precipitation.md#what-changes-across-all-shutdown-dates) | Match 25,740 shutdown starts to continuous treatment for each group, year and fleet. Of 5,039 disagreements on storage, 5,023 were present with the outlet open. Trace the remaining 16 through 128 water balances. Check the entire calendar against the offline atlas, including 284 maxima with their ties. |
| Unreleased | 2026-12-22 | BD-086b · [Hourly drainage at five placements](docs/drainage.md#measured-hours-and-the-drainage-layer) | Keep local pickups separate from shared haulage. Compare recorded and uniform rain at all 173 point-years under four conductivities and three service settings. Rebuild 680 catchments from the elevation grids and replay 20,760 annual balances in the browser. Trace the 30 cm comparisons and the separate 60 cm capacity test back to hourly water stocks. |
| Unreleased | 2026-12-22 | BD-086b · [Moving the cell](docs/storm-operations.md#what-changes-the-result) | Correct the north and south labels on the 100 m translations. The stored areas were in north-up grid order. Check each named row against moving the square, including a southward incline with a known catchment. |
| Unreleased | 2026-12-21 | BD-086b · [When a drier shutdown is harder](docs/hourly-precipitation.md#a-drier-shutdown-can-leave-a-bigger-shortfall) | Plot annual shortfall for each outage start. Inspect tied peaks and trace water through the four days at one point or all three. Check opening and closing stocks, treatment, pickups and shortfall before, during and after the shutdown. |
| Unreleased | 2026-12-21 | BD-086b · [Compare outage calendars](docs/hourly-precipitation.md#move-the-shutdown-across-the-year) | Check every eligible group and date against the pinned wet windows. Separate fleet rankings from storage feasibility and count shared point sets and gauges. Compare the offline browser with the saved water, trip, queue and deferral results. Document all fourteen views and rebuild the hourly comparison from the original NOAA observation. |
| Unreleased | 2026-12-21 | BD-086b · [Move the four-day interruption](docs/hourly-precipitation.md#glencoe-minnesota-june-2024) | Replay both fleets under recorded and uniform rain for every eligible start. Compare ties and reversals, keep the outage date separate from the selected hour, and follow the bookings that reverse the two-truck result at Glencoe on June 15. |
| Unreleased | 2026-12-21 | BD-086b · [Hourly rain in the offline atlas](docs/hourly-precipitation.md) | Follow a measured storm through a seven-day strip, a 24-hour chart, treatment and pickups. Preserve unsupported anchors, station rows and exclusions. Bind links to the input and model digests. Rebuild the study from the archive at publication. Check all station files and reconstruct 43,413 trips in 568 annual simulations. |
| Unreleased | 2026-12-21 | BD-086b · [Timing within a day](docs/hourly-precipitation.md) | Match complete digital station years to the original 771 shared-haulage groups. Compare each recorded hour with the same day's rain spread evenly. Apply the same outage dates to both schedules. Reconcile the trucks, water and tracer, preserve the rejected station years and refuse missing weather. |
| Unreleased | 2026-12-21 | BD-086b · [Hourly precipitation archive](docs/hourly-precipitation.md#freeze-the-hourly-archive) | Capture the dated NOAA hourly release, its field guide and station inventory. Verify each indexed response before sealing the receipt and reject a daily receipt used in its place. Preserve GHCN-Daily as the default. |
| Unreleased | 2026-12-21 | BD-043 and BD-038 · [State records beside the federal filing](docs/state-records.md) | Read Texas and California remaining-capacity records next to each landfill's EPA filing, on one date and in one unit, as a set that is never reduced to a point. Trace every amount to its release, row, unit and notice. Look up who each source names for a site, or every site with an exact name. List the sites where both sources cannot be right, count them again at five design errors and give each an unpriced task. Keep an earlier date's answer when a later capture corrects it. The five new commands match exact fractions computed from the releases for all 110 comparable sites at two dates and two design bands. |
| Unreleased | 2026-12-21 | BD-086b · [Shared haulage](docs/shared-haulage.md) | Schedule three storm cells against the same tankers and receiving bays. Inspect bookings, late calls and per-point shortfalls across 771 hypothetical groups. Replay 725 possible interruption dates in Moreno Valley and test the effect of carrying December inventory into January over 731 days. Check the water, tracer and trip records. Verify a single [atlas bookmark](docs/us-waste-twin.md#read-a-current-edition), preserve its previous receipt and warn open tabs when the selection changes. |
| Unreleased | 2026-12-21 | Website · [Review of the digital twins](README.md#build-the-website) | Correct what the twins say: months gained now match the two dates named, a landfill that files no waste is idle and not counted as taking any (880 at the end of 2023, not 889), large quantities change units cleanly, and Guam is on the map. Make Play, Pause and "Try every spot" work with reduced motion and without WebGL. Find landfills by any part of their name, and carry a pick from any twin to the map. Build each page with the engine's own figures and wording. Line the still pictures up with the live scenes that replace them. Add seven tests over all 894 landfills and three browser jobs, and remove unused code and styles. |
| Unreleased | 2026-12-21 | Website · [Digital twins in the browser](README.md#build-the-website) | Run a storm year on real terrain and rain, fill a landfill layer by layer, decay its gas and measure two lidar flights, for real sites, in the project's Rust compiled to WebAssembly. Match the storm and landfill twins to the Python studies and rebuild all 743 filed methane figures to within 1%. Keep an unchanged plan on its filed closing date: the volume rule had stopped 116 of 794 landfills up to 0.2 years early. Publish only a small extract of US federal data. Show the 41 running commands by the job they do, follow an agent through a deal, and give each of the ten chapters a new share card. |
| Unreleased | 2026-12-21 | BD-140 · [Georgia review workload](docs/georgia-reports.md#how-many-extra-reviews-would-catch-more-short-reports) | Compare the additional reviews and missed short reports from a wider list and older leads. Trace each choice to the last row set available at the starting year. Check 9,684 cases from the workbook rows, keeping conflicts, gaps and newly appearing keys separate. |
| Unreleased | 2026-12-21 | BD-140 · [Five-year watchlist](docs/georgia-reports.md#what-would-a-five-year-watchlist-miss) | Work forward from early warnings and backward from later reports across all 78 file pairs. Account for missing or conflicting reports, allow the same follow-up time for each gap and show how unknown outcomes can reverse a comparison. Check every watchlist row against the workbooks and both ends of the sensitivity range in the browser. [Verify one bookmark](docs/us-waste-twin.md#read-a-current-edition) from the installation receipt and check every retained snapshot in the browser. |
| Unreleased | 2026-12-21 | BD-140 · [Capacity report comparisons](docs/georgia-reports.md#how-well-did-earlier-estimates-hold-up) | Check all 78 pairs of Georgia capacity files and expose every exclusion. Compare two countdown assumptions, separate stock from annual volume, reconcile operating schedules to reported tons where possible and bind saved comparisons to their evidence. Distinguish staged, installed and historical paths on every atlas page. Verify retained releases with [editions](docs/us-waste-twin.md#distinguish-the-installed-edition-from-an-older-copy). |
| Unreleased | 2026-12-21 | BD-140 · [Georgia disposal reports](docs/georgia-reports.md) | Add the isolated EPD register and 36 annual workbooks to the offline atlas. Compare county coverage under seven definitions, inspect 473 shared locations separately from permit histories and bind row links to the study digest. Trace why 85 of 87 complete 2019 rows disagree despite matching sheet sums. Rebuild from the archive and check the projection with Calamine. |
| Unreleased | 2026-12-21 | Website · [franken-waste.com](README.md#build-the-website) | Price a special-waste offer in the browser with the CLI's own Rust, compiled to WebAssembly. Drag the price, density and site life to see where the answer turns. Replay the KA-WST-91 ticket month at two dates, convert units, and try to alter a small ledger under `fwaste-verify`. Read and search the plan, cross-linked by section and identifier. State what runs today and what is still planned. The second edition has eight illustrated chapters, with a balance that tips with the closing date, a map of every price against density, the 20 ranked decisions, every refusal as a tile, and every verb and gate by milestone. Each chapter and plan section has its own share card. |
| Unreleased | 2026-12-21 | BD-086 and BD-086b · [Drainage cutaway](docs/drainage.md) | Inspect a hypothetical drainage layer hour by hour. Test four conductivities against both timing and service changes. Reconcile water and tracer through the layer, sump, treatment and haul slots. Compare both linear stores with 16 full-year external FrankenSim circuits and keep study hashes stable when archived inputs move. |
| Unreleased | 2026-12-21 | BD-086b · [Paired terrain and weather](docs/storm-operations.md#compare-locations-and-gauges-nationwide) | Compare 4,378 direct landfill links in each of two years. Fix the outage dates across common gauges and coordinates. Retain unmatched weather and terrain gaps. Bind saved comparisons to their calculations and replay every supported case in the offline browser. |
| Unreleased | 2026-12-21 | BD-040 and BD-086b · [EPA records](docs/epa-facilities.md) and [3D storm comparisons](docs/storm-operations.md) | Link facilities to the US map, retain competing coordinates and plot permit history. Compare two terrain windows with the same weather. Show daily stocks, trips, tracer, service cost and unmet storage. Keep the duration control separate from the daily table. Protect the current pointer with installed and candidate pins. Recover the six verified renderer files from a retained edition. |
| Unreleased | 2026-12-21 | BD-040, BD-086 and BD-086b · [Federal facilities](docs/epa-facilities.md) and [storm operations](docs/storm-operations.md) | Reconcile 19,535 EPA rows and 8,898 water keys without multiplying permits, features or inspections. Sample a further 3,910 USGS windows. Carry water and tracer mass separately through a hypothetical cell, a pump, constrained treatment and scheduled loads. Retain gaps, alternate coordinates and the original atlas populations. |
| Unreleased | 2026-12-21 | BD-136 · [Compare the two sample readers](docs/field/reader-comparison.md) | Recompute an authorized inspection from the same mapped source rows in Rust. Compare native controls, revisions, links, account bounds, recorded placements and signed fixed charges. Withhold affected billing conclusions when credits or services are unassigned. Recheck current access before handing off rows and issuing the receipt. |
| Unreleased | 2026-12-21 | BD-001 · [Offline mirror](README.md#reconcile-a-native-mirror-with-the-public-capture) | Document the optimized ingest build used to replay both ECHO imports within the existing time limit. The reopened nine-archive store matched all 303 responses. |
| Unreleased | 2026-12-21 | BD-136 · [Field checkpoint](docs/field/drop-admission.md#check-a-sample-at-a-date) | Fix M1 at May 31, 2027 so an earlier deadline cannot trigger the fallback or a later one admit a late sample. Refuse a cluster label without a registered study. Reconstruct the join counts and check shared bounds, residuals, prohibited claims and withdrawal decisions across 13 synthetic steps, including altered logs with recomputed checksums. |
| Unreleased | 2026-12-21 | BD-064, BD-135 and BD-136 · [Ticket month](docs/ticket-month.md) | Reconcile 200 deliveries across 20 days, separate retries from revisions, preserve three review flags and bound waste-only volume. Bind [approved scale exports](docs/field/drop-admission.md) to their tenant, grant, schema and expiry. Replay saved inputs and envelopes. Reject circular corrections and premature M1 fallback, preserve the checkpoint date on refusals and keep per-account claims within their measured bounds. |
| Unreleased | 2026-12-21 | BD-024 · [Landfill known answers](docs/twin-known-answers.md) | Bind seven landfill cases to the register and isolated ingest calculator. Reconcile Texas across all 54 sites, preserve the two negative balances and report the California unit conflict without changing its locked answer. |
| Unreleased | 2026-12-20 | BD-060 · [Scale receipts and custody](docs/ticket-custody.md) | Count retries once, withhold exact balances for unweighed crossings and preserve earlier estimates and placement roles. Check 936 days and three annual totals across a million mixed-unit loads. Detect a misplaced kilogram even when the overall mass agrees. |
| Unreleased | 2026-12-20 | BD-001 and BD-145 · [Methane from orbit](docs/landfill-plumes.md) | Link 663 NASA EMIT V002 plume complexes to their original images and enhancement scenes. Check 7,595 landfill records at five radii, inspect alternate coordinates and compare dated overpasses with EPA filings. Refuse annualization, addition to a gas model and remaining capacity from lidar with runnable inspection commands. |
| Unreleased | 2026-12-20 | BD-001 and BD-145 · [Surface change](docs/landfill-lidar.md) | Screen 7,595 landfill records for repeat lidar, replay 41 USGS tile lists and 174 original elevation tiles, and compare 26 pairs in 3D. Preserve coverage gaps, file exclusions and conflicting locations. Test 41 window widths and separate measured changes from assumed bias and settlement. |
| Unreleased | 2026-12-20 | BD-001, BD-080 and BD-081 · [Airspace history](docs/landfill-airspace.md) | Reconcile 16,444 municipal filings and dated LMOP quantities. Separate new waste from revisions in 11,494 adjacent pairs. Explore illustrative FrankenThreeD layers, test external FrankenSim relaxation against a closed form and distinguish two synthetic settlement histories using held-out readings. |
| Unreleased | 2026-12-20 | BD-001 and BD-040b · [US terrain](docs/national-terrain.md) | Add USGS relief at 7,273 reported points and interactive FrankenThreeD sections for 7,270 complete program records. Route nine external FrankenSim storm traces at two spacings, rank changes, replay captured ranges and retain missing locations and holes. |
| Unreleased | 2026-12-20 | BD-001, BD-085 and BD-085b · [Landfill gas](docs/landfill-gas.md) | Connect 18,670 EPA filings to the national map. Reconstruct methane generation, compare closed landfills with later filings and trace 30-year collection scenarios by material and disposal decade. Check pressure and tracer conservation in a separate FrankenSim experiment. |
| Unreleased | 2026-12-20 | BD-001 and BD-086b · [Precipitation and storage](docs/precipitation.md) | Attach two years of NOAA daily observations to the US and Massachusetts maps. Audit original gauge days, compare storage under daily timing and pump outages, and replay selected days on FrankenThreeD terrain. Check the hourly response against an external FrankenSim run. |
| Unreleased | 2026-12-20 | BD-001, BD-140 and BD-086 · [Landfill terrain and water](docs/landfill-physics.md) | Add a pinned 3D view for 672 Massachusetts disposal areas. Replay external FrankenSim storms, inspect elevation and downhill paths, and flag grid-sensitive results. Keep state and terrain identities together during promotion. |
| Unreleased | 2026-12-20 | BD-001, BD-040b and BD-140 · [US waste twin](docs/us-waste-twin.md) | Compare 2,315,827 included EPA receipts across two cycles, distinguish transfers from landfilling, and trace subtotals to source records. Publish one verified local edition with separate national and Massachusetts views. |
| Unreleased | 2026-12-20 | BD-001 and BD-140 · [Waste fuel and state operations](README.md#inspect-fuel-use-and-state-facility-records) | Compare 2023–2025 fuel use at 545 EIA plant codes. Keep reporting changes separate from operating changes. Inspect Massachusetts landfill classes, historical disposal polygons, status changes and unsplit recycling destinations in a separate local map. |
| Unreleased | 2026-12-20 | BD-001, BD-040 and BD-040b · [US Waste Atlas](README.md#explore-the-us-waste-atlas) | Map 33,235 US records across six EPA datasets, replay 14 filing years, compare annual disposal reports and inspect county gaps. Preserve source identities, unresolved locations and competing links. |
| Unreleased | 2026-12-20 | BD-002 · [Full GHGRP replay](tests/e2e/bd-002/refresh.py) | Verified two complete dates after two refused downloads. The native mirror retained 482 independently dated snapshots sharing 241 unchanged response bodies. Weekly cadence remains unverified. |
| Unreleased | 2026-12-20 | BD-040 · [California registry check](tools/week1_capture/registry_changes.py) | Check each changed California ECHO key against both SWIS dates, preserving multiple matches and the later knowledge cutoff. Keep state identifiers and records local. |
| Unreleased | 2026-12-20 | BD-004 · [Failed page replay](README.md#inspect-a-failed-ghgrp-page) | Record one pinned failure in a private diagnostic store. Verify task timing, repeated writes and refused reads for HTTP errors, empty bodies and incompatible count schemas. |
| Unreleased | 2026-12-20 | BD-002 and BD-004 · [Later observations](README.md#capture-a-later-release-and-reopen-both-dates) | Collect GHGRP, LMOP, ECHO and isolated SWIS releases. Check complete responses, preserve the baseline, verify native reads across cutoffs and refuse unauthorized catalog export. |
| Unreleased | 2026-12-20 | BD-040 · [Registry changes](tools/week1_capture/registry_changes.py) | Compare the original HH reporters across two ECHO releases and identify changes in the local TX and CA review queue. |
| Unreleased | 2026-12-20 | BD-002 · [Repeat-vintage regression](tests/e2e/bd-002/run.sh) | Record measured steps for the bootstrap manifest and the synthetic revision test. Reject a successful Cargo exit that ran zero matching tests. |
| Unreleased | 2026-12-20 | BD-040 · [Native identity replay](tests/e2e/gate-twin-02/native.py) | Reconcile every Grade A pair against the pinned program IDs. Test duplicate reporters, reversed input order and coincident candidates before applying the unchanged 1,120 target. |
| Unreleased | 2026-12-20 | BD-001 · [Federal index inputs](README.md#search-a-pinned-federal-index) | Optionally require a native mirror read for every input page before writing a site index. Record the archive cutoff separately from the last page capture. |
| Unreleased | 2026-12-20 | BD-001 and BD-200 · [Public mirror reconciliation](README.md#reconcile-a-native-mirror-with-the-public-capture) | Replay the nine public capture archives through the native mirror. Check identities, citations and repeat imports. Recover the count archive across planted outages and schema drift. Keep export blocked without release rights. |
| Unreleased | 2026-12-20 | BD-043 and BD-204 · [Federal site replay](tests/e2e/bd-043/federal.py) | Check the installed CLI against the full federal index and run the recovery command from a point refusal. Optionally reconcile Grand Prairie and Badlands with the local state comparison at the capture boundary. |
| Unreleased | 2026-12-20 | BD-001, BD-040 and BD-043 · [Federal site lookup](README.md#search-a-pinned-federal-index) | Search pinned HH and LMOP records offline, inspect ambiguous links and source roles, and test a design-capacity assumption against deduplicated disposal. Keep incomplete histories and negative balances visible. |
| Unreleased | 2026-12-20 | BD-001 and BD-037 · [Offline source inspection](README.md#inspect-a-mirror-publication-offline) | Export release metadata and reuse obligations from the mirror. Inspect status, snapshots, rights, drift and sentinel outcomes offline. Keep the last successful date visible after an outage and refuse changed rights files. |
| Unreleased | 2026-12-20 | BD-001 and BD-200 · [Archive citations](tools/week1_capture/payload.py) | Match a cited WARC record ID to its URL, capture time and body. Require an ID for repeated addresses. Staging keeps each response in order, including redirects and responses with identical bytes. |
| Unreleased | 2026-12-20 | BD-001 and BD-006 · [Mirror recovery](ingest/crates/fwaste-ingest/src/mirror.rs) | Back up only committed, unexpired objects. Check the saved manifest and prefix before restoring, preserve failed fetches and lease history, and read the restored citation by ID. The [drill](tests/e2e/gate-data-05/bd-006.sh) checks the complete CLI sequence, including a refused export at lease expiry. |
| Unreleased | 2026-12-20 | BD-023 and BD-027 · [Step runner](tests/e2e/harness.py) | Keep string and structured recovery actions intact. Reject malformed evidence, missing refusal details and expired steps even when the exit code matches. The trace replay now checks for the specific refusal and rerun command on each damaged input. |
| Unreleased | 2026-12-20 | BD-001 and BD-041 · [Annual disposal history](tools/decision_checks/national.py) | Trace each total, repeated method, empty table and capacity to the archived EPA page and row with `national --history`. Show when the cumulative series exceeds the 2023 design figure. Withhold running totals for incomplete or conflicting filings. |
| Unreleased | 2026-12-20 | BD-001 and BD-204 · [State comparisons from national search](tools/decision_checks/national.py) | Check selected TX and CA reporters at one capture cut, show the exact short-ton thresholds where the sources disagree, and retain shared permit assignments and separate registry evidence. |
| Unreleased | 2026-12-20 | BD-001 and BD-040 · [Nearby landfill search](tools/decision_checks/national.py) | Rank nearby HH and LMOP points by distance, report unlocated records and preserve the full candidate set even when only one point is in range. |
| Unreleased | 2026-12-20 | BD-001, BD-040 and BD-041 · [National landfill lookup](tools/decision_checks/national.py) | Search all 1,125 RY2023 HH reporters and 2,641 LMOP listings, check staged public data and optional registry links, and trace signed balances to their source pages. Keep ambiguous matches visible and withhold balances for incomplete histories. |
| Unreleased | 2026-12-19 | BD-001 · [Native mirror](ingest/crates/fwaste-mirror/src/lib.rs) | Check staged T1 archives by SHA-256 and response count before publishing snapshots. Reject incomplete HTTP bodies and damaged replays. Read one cited page by snapshot ID at a knowledge cut and protect existing output files. |
| Unreleased | 2026-12-19 | BD-001 · [Public capture staging](tools/week1_capture/stage.py) | Stage T1 entities at mirror CAS addresses, verify repeat runs against the complete inventory and compare a facility citation with its reopened object. |
| Unreleased | 2026-12-19 | BD-023 · [Ticket trace verification](tests/e2e/bd-027/check_trace.py) | Match the card replayed from the bundle to the independent calculation. Verify each command and recovery reason, and reject escaped extra steps and durations outside the Rust wire format. |
| Unreleased | 2026-12-19 | BD-001 · [EPA page recovery](tools/week1_capture/payload.py) | Reopen a cited public response and compare its exact bytes with a mirror read. GHGRP and LMOP use the anchored CDX index to skip unrelated downloads. |
| Unreleased | 2026-12-19 | BD-001 · [Capture integrity](tools/week1_capture/report.py) | Reject truncated WARC blocks, incomplete HTTP chunks and missing source pages even when totals agree. Give the failed archive and recovery action. Require a fresh, successful report before comparing it with the anchored copy. |
| Unreleased | 2026-12-19 | BD-001, BD-040 and BD-204 · [EPA registry comparison](tools/week1_capture/frs.py) | Trace all 1,125 landfill reporters to the ECHO program links. Show shared IDs and distances, flag state matches that depend on the chosen ID, and keep later evidence out of earlier site cards. |
| Unreleased | 2026-12-19 | BD-231 · [Texas review replay](tools/decision_checks/texas_review.py) | Reuse edge counts for choices that start with the same sites. Check all subsets and ties under the original time and size limits. |
| Unreleased | 2026-12-19 | BD-044 · [P02 contradictions](tools/decision_checks/contradictions.py) | Reconcile the nine negative balances and the 70 lb/cy field to the actual facilities. Check their identities and positions against a supplied queue and its complete mirror response. |
| Unreleased | 2026-12-19 | BD-204 · [Facility investigation](tools/decision_checks/site_card.py) | Search both state cohorts by EPA name or ID. Trace dated measurements, compare owner and operator starts, check thresholds and show how shared Texas permits change the result. |
| Unreleased | 2026-12-19 | BD-046 · [California role comparison](tools/decision_checks/california_owners.py) | Trace each of the five C024 corrections to dated parent, owner and operator rows. Separate broad public labels from name or brand matches and refuse a cut before the final capture. |
| Unreleased | 2026-12-19 | BD-043 · [California comparison](tools/decision_checks/california.py) | Rebuild all 71 California matches from the SWIS and federal archives. Show registry disagreements, projected disposal and short-ton discrepancies. Preserve the historical pilot while withholding a single-date comparison for mixed dates. |
| Unreleased | 2026-12-19 | BD-236 · [Joint measurement comparison](tools/decision_checks/portfolio.py) | Compare no purchase, single readings and pairs against one quote. Charge all costs once per instrument, share survey bias and AUF uncertainty, and preserve the quote if the search runs out of time or space. |
| Unreleased | 2026-12-19 | BD-231 and BD-235 · [Decision CLI tests](tools/decision_checks/test_texas_sites.py) | Avoid simultaneous writes when the CLI rejects flags before reading stdin. Keep the full input and test exit codes, error handling and recovery. |
| Unreleased | 2026-12-19 | BD-235 and BD-084a · [Read a lifetime survey](tools/decision_checks/e124.py) | Bound net value and the regret of accepting or rejecting after a reported lifetime. Preserve the original quote, distinguish exact break-even from a positive counter and surface incompatible intervals. |
| Unreleased | 2026-12-19 | BD-040 and BD-001 · [National crosswalk](tools/week1_capture/lmop.py) | Export HH and LMOP rows for twin-crosswalk. The source check finds 1,119 unique matches, five missing IDs and one ambiguous ID. It refuses the 1,120 unique-match target. |
| Unreleased | 2026-12-19 | BD-041, BD-040 and BD-231 · [Texas reconstruction](tools/decision_checks/texas_source.py) | Rebuild the 76 Texas matches from the EPA capture and retained state and FRS extracts. Check all 54 eligible balances, report contradictions and near-full errors, and trace equal-cost reviews to the original totals. |
| Unreleased | 2026-12-19 | BD-001 · [EPA capture reader](tools/week1_capture/ghgrp.py) | Read the pinned RY2023 submission directly from the day-one WARC. Export both tables for twin-cumulative, preserving repeated method totals and refusing missing annual coverage. |
| Unreleased | 2026-12-19 | BD-084a · [Offer sensitivity](tools/decision_checks/e124.py) | Read a special-waste profile, bound the value of lifetime evidence across the AUF interval and compare saved quote endpoints. Flag exact break-even counters. The offline comparison carries no authority. |
| Unreleased | 2026-12-19 | BD-231 · [Texas site review](tools/decision_checks/texas_review.py) | Follow a checked selection to permits, signed balances and both sides of each distinct disagreement. Keep mandatory negatives and excluded records visible at every stress width. |
| Unreleased | 2026-12-19 | BD-227 · [F3 reference](tools/decision_checks/test_resampling.py) | Keep the positional counterexample and separately verify 58,000 ID-based resamples across five ranking families. Compare every integer triple and both exact bounds. |
| Unreleased | 2026-12-19 | BD-230 · [Bootstrap reference](tools/decision_checks/bootstrap_reference.py) | Cross-check all 6,705 histogram bins by enumerating unordered market counts. Reject a wrong declared count, mismatched error pattern or unordered ranking before reporting the tail. |
| Unreleased | 2026-12-19 | BD-231 · [Texas review](tools/decision_checks/texas_review.py) | Recheck the saved comparison against the pinned join, every review set and both minimum-cover witnesses. Show ties and the reach of the original choices under stress. Detect duplicate IDs before filtering and withhold recommendations for mixed costs. |
| Unreleased | 2026-12-19 | BD-227 · [Replay steps](tests/e2e/step_log.py) | Reject signed zero in integer fields before Python loses the sign. Detect extra F3 records even when an escaped key precedes a truncated value. |
| Unreleased | 2026-12-19 | BD-227 · [F3 replay](tests/e2e/bd-227/replay.py) | Reject an extra step alongside a valid 12-test summary and recognize incomplete step records even if they end before the run ID. |
| Unreleased | 2026-12-19 | BD-227 and BD-047 · [F3 evaluation](ingest/crates/fwaste-ingest/src/compile/f3_eval.rs) | Check NFC text and state flags before ranking. Accept zero life and reject negative years on both bases. Detect extra replay steps with escaped field names and require durations the Rust verifier can read. |
| Unreleased | 2026-12-19 | BD-230, BD-231 and BD-236 · [Decision examples](tools/decision_checks/test_decisions.py) | Hold observations, prices and payoffs fixed across portfolios. Bound the error-pair input, check the Texas cohort flags and count mandatory reviews against the 64-site limit. |
| Unreleased | 2026-12-19 | BD-008 · [Tracker sync](planning/beads_gen/test_sync.py) | Verify identities, parents and live blockers when resuming a load. Compare all generated fields before any update, protect concurrent edits with the version read from Beads and recheck replacements before releasing old blockers. |
| Unreleased | 2026-12-19 | BD-227 and BD-047 · [Regional evaluation](ingest/crates/fwaste-ingest/src/compile/f3_eval.rs) | Require consistent state flags and a complete partition of 20 markets under the registered fallback. Keep zero-capacity groups from changing the probability of shortfall. Check all 12 tests and give each refusal its own digest and next action in the seven-step gate replay. Simplify two equivalent coordinate and evidence checks flagged by ingest Clippy. |
| Unreleased | 2026-12-19 | BD-230 and BD-231 · [Decision examples](tools/decision_checks/test_decisions.py) | Keep integer gap comparisons exact, reject malformed review certificates and bound the searches. Reject missing or inexact sensor reports before they can make a useless measurement look worth buying. |
| Unreleased | 2026-12-19 | BD-008 · [Tracker sync](planning/beads_gen/test_sync.py) | Check external references and live dependencies before replacing blockers. Exercise failure and recovery with real isolated trackers. Check all 151 gates and 160 closing assignments, task ownership, milestone, role, comments and tracker size. |
| Unreleased | 2026-12-19 | BD-227 · [F3 evaluation](ingest/crates/fwaste-ingest/src/compile/f3_eval.rs) | Check the holdout state, life units, bases and severe thresholds. Require a comparable baseline and verify the fallback before allowing a query. Check all ten Rust test results before accepting the replay. |
| Unreleased | 2026-12-19 | BD-230 and BD-231 · [Offline diagnostics](tools/decision_checks/test_decisions.py) | Reject repeated error pairs, incomplete lifetime models, inexact costs and empty digest pins. Recompute Texas disagreements from source balances when checking the cover. Verify each replay command and its full refusal and recovery record. |
| Unreleased | 2026-12-19 | BD-008 · [Tracker verification](planning/beads_gen/coverage.py) | Return a failing exit code on tracker write errors. Compare generated content and links to both the live tracker and its export after sync, even when the compiler reports no changes. |
| Unreleased | 2026-12-19 | BD-008 · [Task graph](planning/beads_gen/coverage.py) | Publish BD-227 through BD-237 in Beads. Check direct prerequisites even when a downstream test can still reach an omitted input. Reject duplicate tasks and mismatched integration budgets and priorities before sync. |
| Unreleased | 2026-12-19 | BD-227 · [Regional ranking](ingest/crates/fwaste-ingest/src/compile/f3_eval.rs) | Fix order-dependent cap verdicts and fallback digests. Keep equal margins together without consulting the holdout answers. Reject unrepresentable margins. Add the 20 rotations, 190 swaps, both cap policies and an offline comparison of 58,000 replicate counts. |
| Unreleased | 2026-12-19 | BD-230 and BD-231 · [Decision checks](README.md#replay-the-decision-examples) | Count exact tails on two dependence patterns, reproduce the retained Texas conflict graph and test joint information on E124. Check the 11 new tracker rows against the plan, including direct prerequisites, priority overrides and estimates. No field validation or closure is implied. |
| Unreleased | 2026-12-19 | BD-008 · [Decision evidence](planning/plan_parts/80_part_VIII.md#5721-integration-work-and-companion-tests) | Allocate 128 M1 and 36 M2 hours to eight deliverables and three companion tests. Connect regional ranking, Texas evidence review and joint measurement challenges to the existing gate owners. Keep the M0 reserve and all original estimates intact. |
| Unreleased | 2026-12-18 | BD-008 · [Full delivery review](planning/reviews/REALITY_CHECK_2026-12-18.md#follow-up-on-the-full-delivery-path) | Allocate 592 integration hours to three pilot deliverables and 27 companion tests. Check reachability across 207 tasks and 811 blocking edges, including all five journeys and the M4 service-to-books run. Keep the two dated reviews outside admission. |
| Unreleased | 2026-12-18 | BD-023 and BD-027 · Trace evidence | Relay the actual refusal, reason, bound argument and exit. Verify the independent card and eight Rust steps as one transcript. Add 13 negative controls. The golden bytes are unchanged. |
| Unreleased | 2026-12-18 | BD-060 · Custody totals | Bind the report to dated mass allocations. Check a million seeded tickets by day and year, leap dates, bad indices, overflow, permutations and offsetting changes. Resolve the stream formatting and range lint findings. |
| Unreleased | 2026-12-18 | BD-010a · [M0 reality check](planning/reviews/REALITY_CHECK_2026-12-18.md) | Correct the README and implementation guidance. Strengthen 17 tasks in §57 with real-source reproduction, agent reads, complete evidence checks, stream and field reconciliation and the Commercial season. The graph has 554 blocking edges. No capability or milestone is promoted. |
| Unreleased | 2026-12-01 | commits from [`3b187e0`](https://github.com/Dicklesworthstone/franken_waste_management/commit/3b187e0) (no tag, no Release) | Implementation begins: the BD-000 day-1 capture, the BD-152 ask set filed upstream, the Rust workspace with `xtask`, `fwaste-wire`, `fwaste-core`, `fwaste-ledger` (BD-015 closed), `fwaste-verify`, `fwaste-runtime` (supervised subprocesses, exactly-once admission through retry, `LabRuntime` determinism, CLI wiring), `fwaste-sealer` (seed blocks, the denied-read witness), the forecast registry with proper scores and monitors, the claim model with GATE-CLAIM-01's check, the operator-sample preflight tools, the gate runner `fwaste-gaterun` (BD-028), the M0 thin trace from scale ticket to verified receipt (BD-027), the known-answer register with its append-only lock (BD-024), the first decision card `fwaste quote special` (BD-084a), the isolated `ingest/` closure (`fwaste-ingest`, `fwaste-mirror`, DatasetRights, sentinels, ADR-DATA-03 dialects, recovery drill; BD-001..BD-006b), `wastedb` W0 packs + sidecar + `WasteMaterialBundle` wired into all 7 M0 `fwaste wastedb …` verbs and `fwaste units convert --density` (BD-050/BD-055), `fwaste-core::authz` wired live into `fwaste-cli` (`--world`, `--principal`, `--mandate`, `GATE-AUTH-01`; BD-033), `fwaste robot-docs schema` (BD-030 closed), `fwaste robot-docs tour`, `nouns`, `study` (BD-032), bare `fwaste` (`triage`) + `fwaste doctor` (BD-031; `GATE-SURF-01` triage arm), the bead-closure audit `fwaste-verify beads audit` (BD-022), the gate register with `fwaste-verify gates` (BD-008), bitemporal `as-known-at` reads across stores (BD-018; `GATE-DATA-02`), the full WP-05 national landfill twin compiler in `fwaste-ingest::compile` (identity spine + LMOP↔GHGRP Grade-A crosswalk BD-040/`GATE-TWIN-02`, owner alias table with dated edges BD-046/`C024`, cumulative `W(t) = hist ∪ annual` with duplicate quarantine & interval `R`/`Life` BD-041/`GATE-TWIN-07`/`KA-WST-63`/`KA-WST-92`, `QuantitySet` + `CapacityEnvelope` staleness BD-042/`KA-WST-64..65`/`KA-WST-89`, TX AS-187 & CA SWIS/RDRS adapters + MVC-0 `TwinCard`s BD-043/`KA-WST-66`/`KA-WST-76`, contradiction work queue BD-044/`GATE-TWIN-06`, MI EGLE & NC DEQ holdout adapters BD-140a, Top-100 prospective forecast-tape registration in `fwaste-ledger` BD-045/`GATE-TWIN-03`, F3 regional scarcity ranking + `KA-WST-87` + `KILL-TWIN-CAP` BD-047/`GATE-TWIN-01`, and 9 live WP-05 subcommands in `fwaste-mirror`), `fwaste gate status` and every refusal code, KA row and bead the plan names defined (BD-008), `xtask check-safety-policy`, `registries/boundaries.toml`, `franken-stack.lock` and `check-stack-lock` (BD-009), the K.5 KA-to-module matrix held to `registries/ka.toml` (BD-025), one ADR-VER-04 log schema in the verifier and the e2e step runner (BD-023), `fwaste-verify plan check` (BD-008), sealed truth and FWASTE-REF-119 (BD-020), mandate expiry read at the real clock (BD-033), sample forecasts stored, scored from the CAS and monitored (BD-016), log-scored zeros refused and infinite scores fail a monitor closed (BD-016), the BD-000 timestamp CA certificate committed so a clone can re-verify (BD-000), and 10 more M0 CLI verbs wired live in `fwaste-cli` (`effect status`, `replay diff`, `forecast register|score|leaderboard` with plan-bound `--plan`/`--commit`, and `claim show|why|lineage|diff|fuse`; 34 verbs built), M1 identity relations + candidate-independent geometry evidence (BD-040b / `GATE-TWIN-09` M1 arm, review A16), read-only field connectors + Rust-lexer static read-only lint + tenant compartment wall (BD-135 / `GATE-FIELD-01`), and operator-data feasibility `JoinReport` + `DecisionDataContract` + `KILL-WEDGE-DATA` fallback (BD-136 / `GATE-FIELD-02` M1 checkpoint, review R06) wired live into `fwaste-mirror`, the bitemporal store's knowledge frontier refuses any backdated append (BD-018) |
| Unreleased | 2026-11-30 | commit [`960e25d`](https://github.com/Dicklesworthstone/franken_waste_management/commit/960e25d4a481e7daa09cdb2b1bab817a5b9712fe) (no tag, no Release) | Bead review round 4: per-arm gates for DECIDE-01, TWIN-09 and FIELD-02; 13 dependency edges; scoped generator tests; 545 blocking edges |
| Unreleased | 2026-11-30 | first public commit [`93efa99`](https://github.com/Dicklesworthstone/franken_waste_management/commit/93efa99c8476b864c12265b27ff4f078813a2590) (no tag, no Release) | Plan v1.2 with the bead-review amendments, the evidence record, every review, and a bead graph of 177 tasks, 19 epics and 6 milestones |
| Plan v1.2 + bead-review amendments | 2026-11-30 | plan document version (no tag) | Changes made while compiling the plan into beads, marked "added in bead review" in place |
| Plan v1.2 | 2026-11-30 | plan document version (no tag) | External deep review integrated in place; every item dispositioned in Appendix L; Part IX added |
| Plan v1.1 | 2026-11-30 | plan document version (no tag) | Fresh-eyes reviews R-A and R-B integrated |
| Plan v1.0 | 2026-11-30 | plan document version (no tag) | First complete plan |
| Spine v0.2 | 2026-11-30 | plan skeleton (frozen) | [`planning/PLAN_SPINE.md`](planning/PLAN_SPINE.md); the parts were written against it |

## Planning timeline

| When (EST) | Phase | Artifact |
|---|---|---|
| 2026-11-25 13:53 | Owner intent and the research prompt | [`deep_research_prompt.md`](deep_research_prompt.md) |
| 2026-11-25 23:33 | Deep-research report (an input, not verified fact) | [`deep-research-results-chatgpt.md`](deep-research-results-chatgpt.md) |
| 2026-11-30 15:59–16:30 | Research memos R1–R3 | [`planning/research/`](planning/research/) |
| 2026-11-30 16:40 | Brenner question of record | [`planning/brenner/intake/question_of_record.md`](planning/brenner/intake/question_of_record.md) |
| 2026-11-30 17:03–17:23 | Brenner passes B1–B4, evidence case file, Codex cross-exam X1 | [`planning/brenner/analyses/`](planning/brenner/analyses/), [`MOR_CASE.md`](MOR_CASE.md) |
| 2026-11-30 17:34–17:46 | MOR claims audited; idea wizard; lead adjudication ADJ-01..28; MOR report | [`MOR_CLAIMS.jsonl`](MOR_CLAIMS.jsonl), [`planning/idea_wizard/IW_30_5_15.md`](planning/idea_wizard/IW_30_5_15.md), [`ADJ_lead.md`](planning/brenner/analyses/ADJ_lead.md) |
| 2026-11-30 17:38 | Plan spine v0.2 | [`planning/PLAN_SPINE.md`](planning/PLAN_SPINE.md) |
| 2026-11-30 18:39 | Fresh-eyes reviews R-A (Parts 0–IV) and R-B (Parts V–VIII); plan v1.1 | [`planning/reviews/R-A_domain_parts_0_IV.md`](planning/reviews/R-A_domain_parts_0_IV.md), [`R-B_build_parts_V_VIII.md`](planning/reviews/R-B_build_parts_V_VIII.md) |
| 2026-11-30 20:06 | External deep review EXT-1; plan v1.2 | [`planning/reviews/EXT-1_deep_review_2026-11-30.md`](planning/reviews/EXT-1_deep_review_2026-11-30.md) |
| 2026-11-30 20:50 | Bead compiler and first bead load | [`planning/beads_gen/`](planning/beads_gen/) |
| 2026-11-30 21:41–22:48 | Four Codex bead-review rounds and their fixes | [`planning/reviews/BEADS_REVIEW_*`](planning/reviews/) |
| 2026-11-30 23:44 | Portable tooling paths, the plan's change-log entry for the bead review, first public commit | [`93efa99`](https://github.com/Dicklesworthstone/franken_waste_management/commit/93efa99c8476b864c12265b27ff4f078813a2590) |

## Research corpus

Three memos establish what FrankenWaste can reuse and which public data exists.

**Delivered capability**
- R1: FrankenSim's materials database and what waste materials it needs.
- R2: franken_accounting as the book of record for a waste company (landfill closure liabilities, GASB 18, ASU
  2026-02).
- R3: free US and Canadian landfill data: GHGRP, LMOP, FRS, ECHO, and state files from CA SWIS, TX TCEQ, OH, PA,
  NC, NJ and WA.

## Evidence case file and modes-of-reasoning analysis

A neutral case file came first, then two targeted passes and an independent audit (run `20261130T2200Z`).

**Delivered capability**
- [`MOR_CASE.md`](MOR_CASE.md): `E###` evidence rows that the plan cites as Appendix J.
- [`MOR_CLAIMS.jsonl`](MOR_CLAIMS.jsonl): audited claims that the plan cites as Appendix C.
- Pass P01 (value levers) and pass P02 (a twin bench on Texas and California data). Both are reproducible from
  the scripts and public-data extracts in [`.mor/run-20261130T2200Z/repro/`](.mor/run-20261130T2200Z/repro/).

## Brenner hypothesis session and idea wizard

**Delivered capability**
- Four domain passes: B1 (material, airspace and physics); B2 (collection, fleet, transfer, MRF and scrap); B3
  (markets, money and capital); B4 (twin, gym, agency and the wedge).
- One cross-family cross-examination (X1, Codex) and 28 lead adjudication rulings (ADJ-01..28). On a conflict the
  rulings govern.
- The idea wizard winnowed 30 ideas to 5, then expanded to 15 (IW-nn). Each idea maps to a section, a bead and a
  gate.

## The plan

The plan is assembled from [`planning/plan_parts/`](planning/plan_parts/) by
[`planning/plan_tools/assemble.py`](planning/plan_tools/assemble.py) and runs to about 10,200 lines.

**Plan v1.0.** Parts I–VIII and the appendices: the thesis, the epistemic core, the waste enterprise end to end,
the national twin, the gym and agent surface, the substrate and data, verification and kills, and the milestones
and beads.

**Plan v1.1 (fresh-eyes reviews integrated)**
- The score uses unlevered cash, with net debt, working capital and construction capex in the stock.
- The worked example E124 uses short tons throughout, with one airspace-value basis and revised known answers.
- The gym gains the `verbplan-v1` policy format, sealer-drawn seeds and Δ-only held-out receipts.
- The build gains the BD-000 day-1 WARC capture, 12 more beads and an M1.5 checkpoint.

**Plan v1.2 (external deep review integrated; Appendix L dispositions every item)**
- Objective: an `ObjectiveConvention` with one valuation date. Enterprise and equity charters are never mixed
  (v1.1's score counted operating cash twice).
- Gym: value-error certification, the exact-oracle family OR-WST-01..08, absorbing endpoints by level and
  state-conditioned bridges.
- Decisions: a `ShadowPriceVector`, NetEVSI over nonanticipative policies, and declared criteria for
  `Indeterminate`.
- Physics: open-system wet-mass and carbon balances, and a model-conditioned L0.
- Build: `fwaste-gaterun` separate from the std-only `fwaste-verify`, and four gate classes (ADR-VER-08).
- Ambition: Part IX adds journeys X01–X12 and further extensions, each with a first slice, a gate and beads.

**Bead-review amendments (still v1.2)**
- §55.3 makes a gate's milestone a deadline, not a start date.
- ADR-VER-05 gains the bootstrap route and the Records route.
- ADR-VER-04 gains the rule that scripts signal only processes they started.
- 35 dependency edges were added.
- Mixed-stage beads were split (BD-006b, BD-045b, BD-103b, BD-119b), and BD-010a and BD-099b (`wasm-v1`) were added.
- GATE-TWIN-03 and GATE-GYM-04 were each given one register row per arm.
- KA-WST-05 rev 4 was added.

## Review rounds

| Round | Scope | Artifact |
|---|---|---|
| R-A | Domain soundness, Parts 0–IV; arithmetic recomputed | [`planning/reviews/R-A_domain_parts_0_IV.md`](planning/reviews/R-A_domain_parts_0_IV.md) |
| R-B | Buildability, verification and ergonomics, Parts V–VIII | [`planning/reviews/R-B_build_parts_V_VIII.md`](planning/reviews/R-B_build_parts_V_VIII.md) |
| EXT-1 | External deep review of economics, operations, architecture and pins (R01–R11, X01–X12, E01–E39, P01–P31, A01–A25) | [`planning/reviews/EXT-1_deep_review_2026-11-30.md`](planning/reviews/EXT-1_deep_review_2026-11-30.md) |
| Beads, cod | Codex review of 31 sampled beads, then a recheck | [`BEADS_REVIEW_cod_2026-12-01.md`](planning/reviews/BEADS_REVIEW_cod_2026-12-01.md), [`…_recheck.md`](planning/reviews/BEADS_REVIEW_cod_2026-12-01_recheck.md) |
| Beads, cod3 | Review of 15 beads no earlier round had sampled (10 blockers, 15 majors) | [`BEADS_REVIEW_cod3_2026-12-01.md`](planning/reviews/BEADS_REVIEW_cod3_2026-12-01.md) |
| Beads, cod2 | Self-containment review of 14 sampled beads, then a recheck | [`BEADS_REVIEW_cod2_2026-12-01.md`](planning/reviews/BEADS_REVIEW_cod2_2026-12-01.md), [`…_recheck_2026-12-01.md`](planning/reviews/BEADS_REVIEW_cod2_recheck_2026-12-01.md) |

## Bead graph

The beads are compiled from the plan, never written by hand. [`planning/beads_gen/gen.py`](planning/beads_gen/gen.py)
reads the §57 bead tables and the definitions they cite, and writes one self-contained body per bead to
[`planning/beads_gen/desc/`](planning/beads_gen/desc/). [`sync.py`](planning/beads_gen/sync.py) pushes the bodies
and dependencies into br.

**Delivered capability**
- 177 task beads, 19 work-package epics (WP-01..WP-19) and 6 milestone beads (M0, M1, M1.5, M2, M3, M4). The graph
  has 533 blocking edges and no cycles (`br dep cycles`, `bv --robot-insights`).
- Each bead quotes verbatim what an engineer needs: its deliverable, closing evidence, closing gates by arm and
  class, governing decisions, invariants, refusal codes, kills, known answers, Appendix D math, Appendix J
  evidence rows and home-section design text. It also lists its tests.
- [`coverage.py`](planning/beads_gen/coverage.py) fails if any ADR, invariant, kill, gate, planted exploit,
  oracle, refusal code or OPEN item reaches no bead. It also fails if any implementation subsection is less than
  half present across the beads.
- Estimates come from the §56.1a staff-week allocations (152 staff-weeks).

**Fixes from the bead reviews** (the compiler changes are recorded in `planning/beads_gen/patchNN.py`)
- Gate arms: per-arm register rows, so stage-split beads close only their own arm. Gate deadlines are pulled
  forward correctly in the milestone beads.
- Bootstrap: beads that build the verifier and gate runner close on hash-addressed evidence bundles. Their kill
  drills move to GATE-KILL-01's suite.
- Tests: known-answer tests honour stated tolerances, typed verdicts and display rounding. Each closing gate gets
  its own e2e suite.
- Truncation: a Rust `#[derive]` line had been read as a heading, and definitions were cut off at embedded tables.
  Both had silently dropped plan text.

## Bead review round 4 (after the first public commit)

A fresh Codex pass sampled 15 beads that no earlier round had read, including the M2 milestone and the WP-18
epic. It found three recurring generator patterns as well as bead-specific gaps. All fixes landed in
[`960e25d`](https://github.com/Dicklesworthstone/franken_waste_management/commit/960e25d4a481e7daa09cdb2b1bab817a5b9712fe).

**Delivered capability**
- **Per-arm gates.** GATE-DECIDE-01, GATE-TWIN-09 and GATE-FIELD-02 were each closed by two beads at different
  milestones under one register row. Each arm now has its own row, its own `--arm` selector and its own e2e
  directory; the M0 arms sit in §51.1 and appear in MILESTONE-M0.
- **Dependency gaps closed.** 13 edges were added where a bead's own tests needed a component built elsewhere (the
  scorer for BD-115b, the lift ledger for BD-084, the five envelope providers for the BD-161 cockpit, and others).
- **M2 no longer waits on an operator sample.** BD-136 closes on the recorded KILL-WEDGE-DATA disposition when no
  consented sample exists, so the synthetic Shadow gate (GATE-FIELD-04) and M2 stay reachable.
- **Milestone beads show each cap gate's on-fail action.** Their acceptance criteria now require a failing record
  *with* its disposition, and sync keeps them current.

**Fixes**
- Plan: one next-action shape `{kind, argv, why}`, matching ADR-SURF-02; GATE-MAT-01's candidate cards are owned
  by BD-051; dated cash flows make the OR-WST-07/08 7% reruns exact.
- Generator:
  - KA tests compare at the precision §50 gives (µg, cent or stated digit).
  - Scorer fixtures name only the exploits and oracles a bead carries.
  - The work-package home-section fallback no longer pulls §13 ledger text into BD-026 and BD-155.
  - Refusals another bead owns are tested only as context; the REF-712/713 owners were corrected.

## Implementation begins (2026-12-01)

### Knowledge only moves forward in the bitemporal revision store (BD-018, in progress)

GATE-DATA-02 requires that a later revision never changes a result computed as known at an earlier cut, and the
plan says the store "must reject any backdated knowledge path". The revision store checked backdating only within a
cell: a new revision of a series and month could not claim to be known before that cell's last revision. A revision
for a cell the store had not seen before could claim any `known_from`. So after a calibration was computed as known
at a cut, a later append could still slip a backdated observation into it. Every calibration result also carries
the digest of the whole snapshot at its cut, so a backdated revision of any series changed all of them.

**Delivered capability** ([`bitemporal.rs`](crates/fwaste-ledger/src/bitemporal.rs))
- The store keeps a frontier: the latest `known_from` it has committed. An append known before the frontier is
  refused with FWASTE-REF-208 and writes nothing, whatever its cell or series. Every cut before the frontier is
  therefore closed.
- An append exactly at the frontier is accepted, so the revisions parsed from one snapshot can share their
  `known_from`.
- Reopening the store rebuilds the frontier from the file. `RevisionStore::frontier()` exposes it.
- **Tested.** A new GATE-DATA-02 test calibrates as known at a cut, then moves knowledge past it. It shows three
  appends refused with REF-208 and the file unchanged:
  - a month never observed, known before the cut;
  - another series, known before the cut;
  - a month known after the cut but before the frontier.

  After a reopen, the frontier is the same and the refusal holds. An append at the frontier succeeds. The
  calibration and snapshot digest at the cut are byte-identical to before.
- **Verified on the rch fleet** (round 67; not independently verified).
  - `cargo test -j 1 -p fwaste-ledger --no-fail-fast`: 56 passed, 0 failed.
  - Four planted bugs, each applied, tested and reverted on its own, sources byte-identical afterwards. All four
    failed the new test.
    - The store-wide check removed: it also failed the existing same-cell backdating test.
    - The frontier taking the minimum instead of the maximum: only the new test caught it.
    - A `known_from` equal to the frontier refused: the existing persistence test also failed, because it appends
      two revisions known at the same instant.
    - The frontier never recorded.
  - Clippy and the workspace tests ran on a clean checkout of `9bd2de5` plus this change's two files.
    - `cargo clippy --workspace --all-targets -j 1 -- -D warnings` was clean.
    - `cargo test --workspace -j 1 --no-fail-fast` gave 396 passed, 1 failed, 1 ignored. The failure is the
      robot-docs tour's `fwaste doctor` step under the clean checkout, as before, again on worker `trj`.

**Does not claim.** The store does not stamp `known_from` from a clock. A cut at or after the frontier is still
open: an append at the frontier can change a read as known at it. Committed lines are not chained, so deleting a
whole line from `revisions.jsonl` is not detected.

### M1 identity relations (`BD-040b` / `GATE-TWIN-09` M1 arm), read-only field connectors & static lint (`BD-135` / `GATE-FIELD-01`), and operator-data `JoinReport` & `DecisionDataContract` (`BD-136` / `GATE-FIELD-02` M1 checkpoint)

Implemented three M1 exit-gate / review-A16 / review-R06 capabilities inside the isolated `ingest/` closure (`fwaste-ingest` + `fwaste-mirror`; zero new crates, preserving `GATE-SCOPE-01` and `ingest/Cargo.lock`), wired 4 live `fwaste-mirror` CLI subcommands, and verified all 3 live E2E gate scripts via RCH.

**Delivered capability**
- **`BD-040b` (`GATE-TWIN-09` M1 arm, Review A16)** ([`identity_relations.rs`](ingest/crates/fwaste-ingest/src/compile/identity_relations.rs), [`gate_twin_09_m1_bd040b.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_09_m1_bd040b.rs), [`bd-040b.sh`](tests/e2e/gate-twin-09-m1-arm/bd-040b.sh)):
  - Enforces separately sourced `GeometryClaim`s (`forbid_geometry_union`, `certify_point_geometry`, `certify_candidate_independent_edge`), refusing candidate/parcel-only join certification and parcel/footprint unioning with `FWASTE-REF-255` (exit 3, next `fwaste twin link review <edge> --relation`).
  - Refuses site-level crosswalks (`SamePhysicalComplex` / `SiteLevel`, even Grade A) for unit-level mass pooling via `authorize_unit_mass_pooling` (`FWASTE-REF-255`), allowing only validated `CoversUnit` / `UnitLevel` edges.
  - Evaluates all 6 required `GATE-TWIN-09` M1 fixtures (`evaluate_gate_twin_09_m1`): neighboring shared-owner/name facilities (`CoLocated`), MSW + C&D multi-unit site (`CoversUnit` + site crosswalk refused `REF-255`), large parent parcel (`CandidateMatch` + `REF-255`), duplicated regulatory IDs (`CandidateMatch` Grade C + `REF-900`), corporate acquisition (`SameLegalEntity` preserving pre-acquisition `known_at` cuts under `INV-P13`), and wrong candidate polygon (`CandidateMatch` + `REF-255`).
  - Propagates `FWASTE-REF-231` (exit 4, next `fwaste source status <src>`) unchanged on stale source snapshots; includes shrinking `INV-P13` property tests (catching planted backdated splits with `FWASTE-REF-208`) and defect-corpus parser fuzzing (`parse_identity_scenario_json`).
- **`BD-135` (`GATE-FIELD-01`, `INV-FIELD-1`, `INV-FIELD-2`, `INV-P3`)** ([`field/mod.rs`](ingest/crates/fwaste-ingest/src/field/mod.rs), [`field/connector.rs`](ingest/crates/fwaste-ingest/src/field/connector.rs), [`gate_field_01_bd135.rs`](ingest/crates/fwaste-ingest/tests/gate_field_01_bd135.rs), [`bd-135.sh`](tests/e2e/gate-field-01/bd-135.sh)):
  - Strictly read-only `fwaste-ingest::field` connectors (`ExportKind::{ScaleHouseTickets, TelematicsStops, BillingAccounts, ServiceOrders, MaintenanceRecords, SurveyEpochs}`, `TransportMode::FileDropOnly` per `OPEN-FIELD-1`, `ConsentStatus` fail-closed default per `OPEN-FIELD-2`), quarantine → schema-map (`FWASTE-REF-254`, exit 4, `fwaste field quarantine show`) → compartment admission pipeline (`ExportDrop` carries `tenant_id` and canonical `receipt_digest` from drop to receipt), and `TenantCompartment` wall (`FWASTE-REF-705`, exit 7, `block and audit`).
  - Any write-scoped credential (`ConnectorGrant::new` / `parse_connector_grant_json`) refuses with `FWASTE-REF-303` (exit 7, next `fwaste field connector status`).
  - Rust-lexer static read-only call-graph/source lint (`strip_rust_comments_and_strings`, `lint_field_read_only`, `enforce_field_read_only_lint`) passes with 0 violations on the real `ingest/crates/fwaste-ingest/src/field/` tree and refuses planted write handles (`fs::write`, `File::create`, `OpenOptions`, `Command::new`, `TcpStream::connect`, HTTP write verbs, obfuscated `fs :: write`) with `FWASTE-REF-303`.
  - Propagates Shadow study boundary refusals `FWASTE-REF-444` (`fwaste robot-docs study`), `FWASTE-REF-445` (`report a contrast`), and `FWASTE-REF-705` unchanged; includes `INV-FIELD-1`/`INV-P3`/`INV-FIELD-2` shrinking property tests and lexer/grant fuzzing.
- **`BD-136` (`GATE-FIELD-02` M1 checkpoint, Review R06, `INV-FIELD-4`)** ([`field/join_report.rs`](ingest/crates/fwaste-ingest/src/field/join_report.rs), [`gate_field_02_bd136.rs`](ingest/crates/fwaste-ingest/tests/gate_field_02_bd136.rs), [`bd-136.sh`](tests/e2e/gate-field-02-m1-checkpoint/bd-136.sh)):
  - Computes real 1:1 / 1:N / N:1 / M:N join multiplicities, exact decimal coverage/ambiguity percentages, missingness claims, and reconciliation residuals across `TicketToRoute`, `RouteToInvoice`, and `TicketToCell` (applying ticket corrections cleanly), emitting `JoinReport` + `DecisionDataContract` + `TicketMonthFirstResult` (`validates_financial_lift = false` per `ADR-FIELD-02`).
  - Enforces `INV-FIELD-4`: shared multi-account loads NEVER manufacture point per-account mass — accounts stay `AccountMassClaim::IntervalClaim { lo_tons, hi_tons, .. }` and refuse point queries via `request_per_account_point_mass` with `FWASTE-REF-230` (exit 3, next `fwaste site show <id> --set`), while individually weighed loads return `AccountMassClaim::WeighedExact`.
  - Implements both `GATE-FIELD-02` M1 closing routes (`evaluate_gate_field_02_m1`): `ContractEstablished` with a consented sample, or `KillWedgeDataFired(KillWedgeDataRecord)` when no consented sample exists at M1 (deferring FL-1 Shadow to M3 while preserving synthetic Shadow drills and public-twin journeys).
  - Verifies metamorphic row-order permutation invariance (byte-identical canonical JSON and digest), `INV-FIELD-4` shrinking properties, `FWASTE-REF-444`/`445`/`705` propagation, and JSON/CSV parser fuzzing.
- **Live `fwaste-mirror` CLI wiring** ([`fwaste-mirror/src/lib.rs`](ingest/crates/fwaste-mirror/src/lib.rs), [`mirror_cli.rs`](ingest/crates/fwaste-mirror/tests/mirror_cli.rs)): added `twin-identity-relations`, `field-ingest-drop`, `field-lint-readonly`, and `field-join-report`, exercised end-to-end as compiled binary invocations in `cli_end_to_end_bd040b_bd135_bd136`.

**Verification & honesty**
- `cargo fmt --manifest-path ingest/Cargo.toml -p fwaste-ingest -p fwaste-mirror --check` and `bash -n` on all 3 new E2E scripts: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`):
  - `cargo +1.100.0 clippy --manifest-path ingest/Cargo.toml --workspace --all-targets -j 1 --locked -- -D warnings` (`vmi1149989`): exit 0, **0 warnings**.
  - `cargo +1.100.0 test --manifest-path ingest/Cargo.toml --workspace -j 1 --locked -- --nocapture --test-threads 1` (`hz2`): exit 0, **87 passed, 0 failed, 0 ignored** (including `gate_twin_09_m1_bd040b` 5/5, `gate_field_01_bd135` 6/6, `gate_field_02_bd136` 5/5, `mirror_cli` 7/7); **90/90** emitted ADR-VER-04 log lines verified with **0 schema errors**.
  - Live E2E scripts (`FWASTE_CARGO_TOOLCHAIN=+1.100.0`): `bd-040b.sh` (exit 0, 6 steps), `bd-135.sh` (exit 0, 8 steps), `bd-136.sh` (exit 0, 7 steps); scripts then polished with `sed 's/^[^{]*//'` and syntax-checked (`bash -n` exit 0) so every stdout ADR-VER-04 line starts at column 0.
  - Root regression checks (`vmi1152480`): `doc_commands` (4/4), `gate_scope_01` (15/15), `safety_policy` (8/8), `stack_lock` (4/4), `stack_use` (4/4) — **35/35 passed**, exit 0.
- Not run / open: the 3 E2E `.sh` scripts were not re-executed after the one-line `sed 's/^[^{]*//'` stdout-prefix polish (checked with `bash -n`); `br sync --flush-only` was skipped due to concurrent `.beads/issues.jsonl` edits; `BD-040b`, `BD-135`, and `BD-136` remain open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### Ten finished M0 engines wired live into `fwaste-cli`: `effect status`, `replay diff`, `forecast register|score|leaderboard`, and `claim show|why|lineage|diff|fuse` (BD-013, BD-015, BD-016, BD-009; 34 verbs built)

Wired 10 already-built M0 domain engines (`fwaste_ledger::journal::status`, `fwaste_ledger::forecast_registry::{register, resolve}`, `fwaste_ledger::forecast_score::score_in`, `fwaste_verify::verify_bundle`, and `fwaste_core::claim::{ClaimRecord, QuantitySet, assume_independent}`) live into the `fwaste` binary (raising `BUILT` from 24 to 34 verbs, making 8 more refusal next actions runnable end-to-end, and unblocking `franken-stack.lock`'s declared `asupersync` consumer command `fwaste effect status <key>`).

**Delivered capability** ([`verbs.toml`](registries/verbs.toml), [`verbs.rs`](crates/fwaste-cli/src/verbs.rs), [`effect_cmd.rs`](crates/fwaste-cli/src/effect_cmd.rs), [`forecast.rs`](crates/fwaste-cli/src/forecast.rs), [`claim_cmd.rs`](crates/fwaste-cli/src/claim_cmd.rs), [`run.rs`](crates/fwaste-cli/src/run.rs), [`claim_cli.rs`](crates/fwaste-cli/tests/claim_cli.rs), [`effect_forecast_replay_cli.rs`](crates/fwaste-cli/tests/effect_forecast_replay_cli.rs))
- **`fwaste effect status <key> [--run <dir>]`** (BD-015 / BD-017 / BD-009 `franken-stack.lock` consumer; `FWASTE-REF-533` next action): calls `fwaste_ledger::journal::status` over the committed synced prefix (ignoring torn tails), returns `status: "committed"` with `cas:<key>` receipt or `status: "not_committed"`, enforces expired mandates at the real clock (`FWASTE-REF-301`, exit 7) without leaking status, refuses chain tamper (`FWASTE-REF-530`, exit 8), and refuses reused occurrence with changed payload (`FWASTE-REF-532`, exit 6).
- **`fwaste replay diff [--a <dir> --b <dir> --as-known-at <t>]`** (BD-015 / BD-021; `FWASTE-REF-531` next action): verifies both raw ledgers and exported receipt bundles (`fwaste_verify::verify_bundle` when `MANIFEST.sha256` exists), supports bitemporal `--as-known-at <t>` (`INV-P13`), returns exit 0 on bitwise match, refuses divergence with `FWASTE-REF-531` (exit 8) naming the first diverging `seq` and heads, and propagates `FWASTE-REF-530` on bundle/journal tamper.
- **`fwaste forecast register|score|leaderboard`** (BD-016; `FWASTE-REF-182` next action) and first live plan-bound ledger commit actuator (`--plan` → `--commit <plan_digest>`):
  - `forecast register` enforces `ActionClass::ForecastRegister` (`Sim`/`Reality` only, Charter `--mandate` required), validates `ForecastRecord` and prospective horizon (`FWASTE-REF-206`, exit 3), computes deterministic `plan_digest` on `--plan` with zero disk writes, and commits idempotently via `Writer::open` + `forecast_registry::register` on `--commit <plan_digest>` (emitting `cas:<key>` receipts).
  - `forecast score` runs pure read-only proper scoring via `forecast_score::score_in` (supporting Quantiles, Categorical, and CAS-backed Sample forecasts; enforcing `FWASTE-REF-206` on pre-registration publication), and commits `ResolutionRecord`s into the ledger when given `--commit <plan_digest>` + valid `--mandate` (guarded by `ForecastRegister` authz).
  - `forecast leaderboard` aggregates exact rational (`Ratio` → `Decimal`, zero `f64`) mean scores and paired excess over each model's declared baseline filtered by `--model`, `--vintage`, and bitemporal `--as-known-at <t>`.
- **`fwaste claim show|why|lineage|diff|fuse`** (BD-013, `GATE-CLAIM-01`; next actions for `REF-210`, `REF-213`, `REF-214`, `REF-232`, `REF-905`): decodes stored claims via `ClaimRecord::decode` (preserving typed `FWASTE-REF-210` on missing evidence/basis), enforces `--require-known` (`FWASTE-REF-201`, exit 3), `--cite-as-measured` (`FWASTE-REF-232`, exit 4, including back-cast ancestors), multi-hop DAG lineage + `--against` / `--assume-independent` (`FWASTE-REF-214`, exit 3), exact common-basis point deltas in `claim diff`, and `QuantitySet` fusion in `claim fuse` (`FWASTE-REF-213` with runnable `--rule union` next action, `FWASTE-REF-230` and `FWASTE-REF-904` on `--point` returning the full set/contradiction). Ancestor provenance pointers serialize with `ancestor_evidence_class` so every envelope passes `GATE-CLAIM-01` (`claimcheck`) with 0 violations.
- Added executable E2E wrappers [`tests/e2e/bd-013-cli/run.sh`](tests/e2e/bd-013-cli/run.sh), [`tests/e2e/bd-015-effect-replay/run.sh`](tests/e2e/bd-015-effect-replay/run.sh), and [`tests/e2e/bd-016-cli/run.sh`](tests/e2e/bd-016-cli/run.sh).

**Verification & honesty**
- `cargo fmt --all --check` and `bash -n` on all 3 new E2E scripts: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`):
  - `cargo +1.100.0 clippy --workspace --all-targets -j 1 --locked -- -D warnings` (`ovh-a`): exit 0, **0 warnings** across all 158 crates.
  - `cargo +1.100.0 test --workspace -j 1 --locked` (`vmi1227854`): exit 0, **396 passed, 0 failed, 1 ignored** — including `xtask --test verb_registry`, `fwaste-cli --test doc_commands`, `schema`, `cli` (all 8 newly runnable refusal next actions executing live with exit 0), `claim_cli` (14/14 ADR-VER-04 steps checked in-process by `fwaste_verify::e2e::check_steps`), and `effect_forecast_replay_cli` (9/9 + 16/16 = 25/25 ADR-VER-04 steps checked in-process by `check_steps`).
- Not run / open: invoking the 3 standalone bash wrapper scripts separately hit transient `RCH-E330` disk-budget refusals on `hz3` (their exact underlying integration test targets passed inside the full workspace test run); `br sync --flush-only` was skipped due to concurrent `.beads/issues.jsonl` edits; `BD-013`, `BD-016`, `BD-017`, and `BD-009` remain open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### The BD-000 timestamp bundle carries its CA certificate, so a clone can re-verify it (BD-000)

The day-1 capture bundle is anchored by RFC 3161 tokens. Its `verify.txt` records `Verification: OK` for the
FreeTSA token, a check that needs FreeTSA's root certificate. That certificate sat in the working tree but was never
committed: the `*.pem` rule in `.gitignore`, meant for secrets, caught it. A fresh clone therefore could not re-run
the check its own bundle records. It also failed `the_committed_bootstrap_bundles_verify_and_a_tampered_copy_does_not`,
which counts that file.

**Delivered capability** ([`.gitignore`](.gitignore),
[`freetsa-cacert.pem`](evidence/bootstrap/BD-000/timestamps/freetsa-cacert.pem))
- The certificate is committed. A narrow exception un-ignores only `*-cacert.pem` files under a bootstrap bundle's
  `timestamps/` folder; every other `.pem` stays ignored.
- **Checked locally with `openssl`** (no build). The certificate is a self-signed FreeTSA root, valid to 2041. It
  signs the bundle's `freetsa-tsa.crt`. With it, `openssl ts -verify` on `freetsa.tsr` against `manifest.tsq` gives
  `Verification: OK`, and the manifest's SHA-256 matches the one `verify.txt` records. Its fingerprint was not
  compared against one published by FreeTSA.
- **Verified on the rch fleet** (not independently verified). On a clean checkout of `87c985b`,
  `cargo test -j 1 -p fwaste-verify --test gate_verify_01` failed the bundle test (6 unattested files, 7 expected).
  With the certificate added it passed, 7 of 7.

### A log-scored forecast gives every category a positive probability; a monitor refuses an infinite score (BD-016, in progress)

A categorical forecast scored by the log rule could register a probability of 0. If that category then happened,
its score was infinite, and a monitor left the pair out of its mean. That excused the model's worst possible miss:
the more confidently wrong the model, the less the monitor saw of it. A resolution must name a listed category, so
in a ledger an infinite score can only come from such a zero.

**Delivered capability** ([`forecast_registry.rs`](crates/fwaste-ledger/src/forecast_registry.rs),
[`forecast_score.rs`](crates/fwaste-ledger/src/forecast_score.rs))
- Registration refuses a log-scored forecast that gives any category probability 0 (exit 2, naming the category).
  A zero stays legal under the Brier score, whose worst score is a finite 2.
- A monitor that meets an infinite score refuses the evaluation rather than leaving the pair out. With the
  registration check, this is the guard for a record written before the check existed.
- **Tested.**
  - The registry's malformed-record cases gain a log-scored zero, and its accepted cases gain a zero under Brier.
  - In a real ledger, a log-scored zero is refused. The same forecast under Brier registers, resolves and breaches
    its monitor (mean excess 3/2 over one pair). Read under the log rule, that pair makes the monitor refuse.
- **Verified on the rch fleet** (round 65; not independently verified).
  - `cargo test -j 1 -p fwaste-ledger`: 55 passed, 0 failed.
  - Two planted bugs, each applied, tested and reverted on its own, sources byte-identical afterwards:
    - registration accepting a log-scored zero failed `malformed_records_are_rejected_before_anything_is_written`
      and the new ledger test;
    - a monitor leaving an infinite score out again failed the new ledger test.
  - The other agent's uncommitted CLI work in the tree does not compile, so clippy and the workspace tests ran on a
    clean checkout of the parent commit plus this change's four files (`rch exec --clean-overlay`).
    - `cargo clippy --workspace --all-targets -j 1 -- -D warnings` was clean.
    - `cargo test --workspace -j 1 --no-fail-fast` gave 391 passed, 2 failed, 1 ignored. Neither failure touches
      forecasts.
      - The BD-000 bundle test counted a certificate that was never committed (fixed in the next entry).
      - The robot-docs tour's `fwaste doctor` step refused with FWASTE-REF-205. Run from the root of the same
        clean checkout, `fwaste doctor` exits 0 with its wastedb pins verified. The tour runs doctor from a
        temporary folder under the worker's build directory, and doctor searches that folder's ancestors for a
        `wastedb/` tree. That search most likely found a different tree on the worker. Not fixed here.

**Does not claim.** The pure `score` function still returns `Score::Infinite` for a zero, as the log rule defines.
Only registration and monitors changed.

### Sample forecasts: stored before they register, scored from the CAS, and monitored (BD-016, in progress)

ADR-FCST-01 lets a forecast register its distribution as quantiles or as a sample digest. Until now a sample
forecast registered with a digest alone, and nothing ever read its values. Its score was `NotComputable`, and a
monitor left the pair out. That left two ways for a model to escape the register-before-resolve rule:
- the forecaster could register a digest and never produce the values, or produce them only when the outcome
  favoured the forecast;
- a model that registered samples was never monitored, so it could never breach and be demoted (ADR-FCST-03).

**Delivered capability** ([`forecast_registry.rs`](crates/fwaste-ledger/src/forecast_registry.rs),
[`forecast_score.rs`](crates/fwaste-ledger/src/forecast_score.rs),
[`forecast_score` tests](crates/fwaste-ledger/tests/forecast_score.rs))
- **Stored before it registers.**
  - `store_sample` writes a sample's values to the ledger's CAS, in draw order, as a canonical JSON array of
    decimals under the kind `forecast_sample`, and returns the distribution to register.
  - Registration reads the sample back, re-hashes it and counts it. A sample that is missing, altered or not the
    registered size is refused (exit 2) and pointed at `store_sample`.
- **Scored exactly.**
  - The CRPS of the sample's empirical distribution is `(1/n) Σ|x_i − y| − (1/(2n²)) Σ_i Σ_j |x_i − x_j|`. It is
    computed exactly, in n log n over the sorted values, and written to 18 places.
  - `score_in` reads the values from the ledger's CAS, and `score_sample` takes them. Either way, values that do not
    hash to the registered digest are FWASTE-REF-530.
  - `known_at`, and so `fwaste forecast show`, now carries a real score for every resolved sample forecast.
- **Monitored.**
  - `Monitor::evaluate_in` scores sample pairs from the CAS.
  - `Monitor::evaluate`, which has no ledger, now refuses a pair it cannot score rather than leaving it out.
  - A missing, altered or expired sample fails the evaluation, and is never skipped.
- **Tested.**
  - Hand values (one draw, two, four in two orders, and a three-draw case).
  - 512 generated samples against an independent oracle, the exact integral of `(F_n(t) − 1{t ≥ y})²`.
  - Reordered, shortened or changed values are refused with REF-530.
  - In a real ledger: a sample that was never stored, and one registered with the wrong size, are refused; three
    months of model and baseline samples are scored and breach the monitor (mean excess 5800/3); then altering a
    stored sample makes `read_sample`, `known_at` and `evaluate_in` all refuse with REF-530.
  - The registry test's sample case now stores its sample first, and an unstored sample joins its malformed-record
    cases.
- **Verified** (self-run on the rch fleet; not independently verified): `cargo test -p fwaste-ledger` passes, 54
  tests, among them the three new ones and the updated registry test (vmi1264463). The workspace runs 392 passed,
  0 failed, 1 ignored (ovh-a). Seven planted bugs, one per remote run and each reverted byte for byte, each fail a
  test:
  - the pairwise weight off by one;
  - the spread term dropped;
  - the values never compared with the registered digest;
  - registration not checking the sample is stored;
  - the stored sample's size not checked;
  - `known_at` scoring without the ledger;
  - the ledger-less monitor leaving sample pairs out, as before.

  Clippy `-D warnings` is clean (hz2). Its first run failed on a worker fault (ovh-a lost a build-script file in
  its target directory), not on a lint, and was re-run.

**Does not claim.**
- `fwaste forecast monitor` still calls `Monitor::evaluate`. A model that registers samples now gets a refusal
  there instead of a silent omission, until the verb calls `evaluate_in`. That verb's file is another agent's
  uncommitted work in progress, so it was left alone.
- Not built here: the widened interval on a breach, censored outcomes, or sample upload through the CLI.
- An infinite log score, from a categorical model that gave the outcome probability 0, is still left out of a
  monitor's pairs. That excuses the model's worst miss; how such a pair should count is still undecided.

### Mandate expiry is read at the real clock, not at `--as-of` (BD-033, in progress)

`fwaste` checked a mandate's expiry against the `--as-of` instant when one was given. `--as-of` cuts what a read
sees in transaction time; it is not the time the action is taken. So `--as-of 2023-01-01T00:00:00Z` backdated an
expired mandate into force: a call carrying it was authorized, and its envelope named the expired mandate. No built
verb commits through a mandate yet, but `fwaste forecast register` is being wired to this path.

**Fix** ([`run.rs`](crates/fwaste-cli/src/run.rs), [`authz_cli.rs`](crates/fwaste-cli/tests/authz_cli.rs))
- Authorization always reads the real clock. `--as-of` still cuts reads exactly as before.
- GATE-AUTH-01's CLI test gains a step: a mandate that expired in November 2023, presented with
  `--as-of 2023-01-01T00:00:00Z`, is refused with FWASTE-REF-301 (exit 7) naming the expiry.
- **Verified** (self-run on the rch fleet; not independently verified): `cargo test -p fwaste-cli --test authz_cli`
  passes (ts1). Restoring the old line, so that authority is read at `--as-of` again, fails the new step
  (`refuse-expired-mandate-backdated`), and the source was restored byte for byte. Clippy `-D warnings` is clean
  (ovh-a). The workspace runs 389 passed, 0 failed, 1 ignored (ts1).

**Does not claim.** The rest of BD-033 stands as it was: no verb yet commits a Sim effect through a mandate.

### Sealed truth in the sealer: exact `TruthParcel`s, FWASTE-REF-119, sealed under a digest (BD-020, in progress)

ADR-STREAM-02 splits parcel state in two. The agent sees custody and claims, while the sealer holds the parcel's
exact composition, and that composition must be conserved at every event (INV-STREAM-2). Without it,
MRF-diverted paper keeps its degradable carbon in landfill gas (PX-WST-05). BD-020's first slice built the sealed
store, seed blocks and the denied-read witness. Truth, the store's other occupant, did not exist, and
FWASTE-REF-119 had no code.

**Delivered capability** ([`truth.rs`](crates/fwaste-sealer/src/truth.rs),
[`store.rs`](crates/fwaste-sealer/src/store.rs), [`seal.rs`](crates/fwaste-sealer/tests/seal.rs))
- **`TruthParcel`**: dry mass by component, water, and the degradable carbon each component still holds. Each
  mass is a whole count of the world's truth quantum and crosses the wire as a canonical decimal string. A parcel
  is well formed with no negative mass and no component holding more degradable carbon than dry mass.
- **Exact operations.**
  - `split` divides every component by weight using largest remainder. Degradable carbon and the rest of each
    component's dry mass are divided separately, so no part can hold more carbon than dry mass.
  - `merge` adds parcels.
  - `remove_water` takes water out and reports what left.
  - `check_event` holds any event to INV-STREAM-2: what the parcels held before equals what they hold after plus
    what left, component by component, for dry mass, water and carbon. The budgets are never balanced against each
    other.
  - A breach is FWASTE-REF-119 (exit 8, a kernel bug; `RefCode` gains it, with retry class `never`).
- **Sealed in the store.** `SealedStore::put_truth` checks a world's parcels and writes them as canonical JSON to
  `truth/<world>.json` (0600, in a 0700 directory, replaced atomically). It returns the digest a receipt commits to.
  `SealedStore::truth` reads them back only under that digest, so an edited file fails (exit 8), and re-checks
  INV-STREAM-2. Truth that breaks it is refused even under its own digest, and is never sealed.
- **The witness covers truth.** `fwaste-sealer witness` now also probes the sealed truth. From another account,
  the listing, key, draw log, truth and an absent item are all denied alike.
- **Tested.**
  - 2,000 generated parcels and splits each conserve every component exactly and merge back to the same mass.
  - Each malformed parcel, an over-large water removal, and an event that loses water or relabels dry mass are
    each refused with REF-119, naming the component.
  - Masses round-trip as canonical strings, and a leading zero, a fraction, a `+` or a bare number is refused.
  - The store round trip, an edited file, a breaching file under its own digest, a repeated parcel id, a bad world
    id and an unsealed world are all covered.
- **Verified** (self-run on the rch fleet; not independently verified): `cargo test -p fwaste-sealer -p fwaste-core`
  passes (hz4). The workspace runs 389 passed, 0 failed, 1 ignored (ts1). Seven planted bugs, one per remote run and
  each reverted byte for byte, each fail a test:
  - the units left over after the floors never handed out;
  - a split dividing each component's whole dry mass as well as its carbon;
  - more carbon than dry mass accepted;
  - an event's water never compared;
  - a sealed file read without its digest checked;
  - sealed truth read back without INV-STREAM-2 checked;
  - the witness never probing the truth.

  Clippy `-D warnings` found one test assertion (`cloned_ref_to_slice_refs`). It was fixed, and clippy and the
  sealer's unit tests were re-run on it: clippy is clean (ts1) and the 10 unit tests pass (ts1). The host stopped
  the round's script for low memory before it logged its last two results; both were read from their own logs.

**Does not claim.**
- Not built here:
  - the observation operators through which truth reaches agents;
  - decay of degradable carbon into gas, which needs the stream kernel's chemistry (M1, BD-060/061);
  - the mark tables;
  - opening a world from a seed block.
- No kernel calls `check_event` yet. The stream kernel is M1 work.
- GATE-SEAL-01 still needs the sealer's OS user and its record from the independent runner.

### WP-05 M1/M1.5 completion: `BD-044` (`GATE-TWIN-06`), `BD-140a` (MI/NC holdouts), `BD-045` (`GATE-TWIN-03` registration), `BD-047` (`GATE-TWIN-01` / `KILL-TWIN-CAP` / `KA-WST-87`), and live `fwaste-mirror` CLI wiring (in progress)

Completed the final four code beads of WP-05 (`fw-2an`) inside the isolated `ingest/` workspace (`fwaste-ingest::compile` + `fwaste-mirror`, zero new crates — `GATE-SCOPE-01` ≤ 2 ingest crates preserved), wired four additional live WP-05 subcommands into `fwaste-mirror` (9 WP-05 subcommands total), and aligned all 8 WP-05 test suites + `mirror_cli` with the newly landed `fwaste_verify::e2e::check_steps` ADR-VER-04 `NextAction` schema (`47704c5`).

**BD-044 (`GATE-TWIN-06`, `IW-05` — Contradiction work queue)**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/work_queue.rs`](ingest/crates/fwaste-ingest/src/compile/work_queue.rs): `WorkQueueItem`, `ImpactOfEvidence` graph (plan §60.1), `rank_work_queue` (ranking strictly by `net_evsi_cents` so review `R07` low-volume high-liability beats high-volume no-decision-reversal — never by tonnage), `evaluate_gate_twin_06` (verifying all 9 P02 TX/CA negative-remaining sites + the `70 lb/cy` rate anomaly appear in Top 20 alongside `R07` ordering), `total_selected_net_evsi` (`FWASTE-REF-408` refusal on shared-latent additive sums and heuristic VOI promotion), `check_queue_prospective_registration` (`INV-P4`, `FWASTE-REF-206`), and `INV-TWIN-7` non-silent propagation of `ContradictionKind::UnitAsRateField`.
- Added [`ingest/crates/fwaste-ingest/tests/gate_twin_06_bd044.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_06_bd044.rs) (3 tests incl. shrinking `proptest!`) and executable [`tests/e2e/gate-twin-06/bd-044.sh`](tests/e2e/gate-twin-06/bd-044.sh).

**BD-140a (Holdout-state adapters: Michigan EGLE & North Carolina DEQ)**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/holdout.rs`](ingest/crates/fwaste-ingest/src/compile/holdout.rs): `parse_mi_egle_with_dialect` (`ADR-DATA-03` dialect handling of FY25 MI EGLE reports), `reproduce_mi_capacity_table` (reproducing E209 FY25 `22.6M cy` remaining/disposal summary, `18%` import share, `14%` Canada share, with `FWASTE-REF-231` boundary propagation on stale snapshots and `INV-P13` bitemporal cut invariance), and `parse_nc_deq_csv` (per-site remaining capacity + E208 posted tip fees + `FWASTE-REF-257` duplicate-key guard).
- Added [`ingest/crates/fwaste-ingest/tests/bd_140a_holdout.rs`](ingest/crates/fwaste-ingest/tests/bd_140a_holdout.rs) (2 tests incl. shrinking `proptest!` for `INV-P13`) and executable [`tests/e2e/bd-140a/run.sh`](tests/e2e/bd-140a/run.sh).

**BD-045 (`GATE-TWIN-03` M1.5 registration arm — Top-100 prospective forecast tape)**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/forecast_tape.rs`](ingest/crates/fwaste-ingest/src/compile/forecast_tape.rs): `register_gate_twin_03_top_100` registering 100 twin life sets prospectively into a real `fwaste-ledger` journal via `fwaste_ledger::forecast_registry::register` with an external `AnchorRef` timestamp strictly prior to the first TX/MI release after M0 (refusing late timestamps with `FWASTE-REF-206`), and `verify_forecast_tape_offline` verifying the exported ledger bundle offline (`INV-P4`, `FWASTE-REF-408` boundary check).
- Added [`ingest/crates/fwaste-ingest/tests/gate_twin_03_bd045.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_03_bd045.rs) (2 tests incl. `proptest!` for `INV-P4`) and executable [`tests/e2e/gate-twin-03-registration/bd-045.sh`](tests/e2e/gate-twin-03-registration/bd-045.sh).

**BD-047 (`GATE-TWIN-01` cap gate + `KILL-TWIN-CAP` + `KA-WST-87`)**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/f3_eval.rs`](ingest/crates/fwaste-ingest/src/compile/f3_eval.rs): `evaluate_f3_gate_twin_01` evaluating F3 regional scarcity ranking on the frozen 20-market / 190-pair denominator (v1.2 E24) with deterministic market-block bootstrap (`B = 200`), `combine_regional_expansions` (`KA-WST-87` exact correlated vs independent shortfall probability + `FWASTE-REF-910` refusal when summing correlated expansions as independent), `check_market_hhi_claim` (`FWASTE-REF-402` refusing catchment-as-legal-market HHI), `RegionalLifeInterval::require_point` (`FWASTE-REF-440` refusing point regional life), and both `ADR-VER-08` cap-failure paths (`F3GateOutcome::KillTwinCapTriggered` preserving offline-verifiable Catalogue + publishing-state one-method sets while refusing withdrawn GHGRP `C − W` & non-publishing scarcity queries, and `F3GateOutcome::FailedCapNoKill` under a narrower kill trigger).
- Added [`ingest/crates/fwaste-ingest/tests/gate_twin_01_bd047.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_01_bd047.rs) (3 tests incl. `proptest!` for pair conservation and correlated shortfall dominance) and executable [`tests/e2e/gate-twin-01/bd-047.sh`](tests/e2e/gate-twin-01/bd-047.sh).

**Live `fwaste-mirror` CLI wiring & ADR-VER-04 schema alignment**
- Added 4 live subcommands to [`ingest/crates/fwaste-mirror/src/lib.rs`](ingest/crates/fwaste-mirror/src/lib.rs): `twin-tasks`, `twin-parse-mi`, `twin-forecast-tape`, and `twin-f3-eval`, exercised end-to-end against the real `fwaste-mirror` binary in `cli_end_to_end_wp05_m1_tasks_mi_tape_f3` ([`mirror_cli.rs`](ingest/crates/fwaste-mirror/tests/mirror_cli.rs)).
- Upgraded `next_actions` serialization across all 8 WP-05 test suites and `mirror_cli.rs` to emit canonical `FMT-ENV-1` `NextAction` objects (`{"kind": "cmd"|"human", "argv": [...], "why": "..."}`), verified 69/69 emitted ADR-VER-04 lines with 0 errors against `fwaste_verify::e2e::check_steps`.

**Verification & honesty**
- `rustfmt --edition 2024` + `cargo fmt --manifest-path ingest/Cargo.toml -p fwaste-ingest -p fwaste-mirror --check` + `bash -n` on all 4 new E2E scripts: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`, `ts1`): `clippy --manifest-path ingest/Cargo.toml --workspace --all-targets -- -D warnings` (0 warnings); `cargo test --manifest-path ingest/Cargo.toml --workspace -- --nocapture --test-threads 1` (70 passed, 0 failed, 0 ignored: `fwaste-ingest` 64, `fwaste-mirror` 6; all 69 emitted ADR-VER-04 JSON lines pass `check_steps` schema with 0 errors).
- Live E2E scripts (`FWASTE_CARGO_TOOLCHAIN=+1.100.0`): `tests/e2e/gate-twin-06/bd-044.sh` (exit 0, 3/3 steps), `tests/e2e/bd-140a/run.sh` (exit 0, 3/3 steps), `tests/e2e/gate-twin-03-registration/bd-045.sh` (exit 0, 3/3 steps), `tests/e2e/gate-twin-01/bd-047.sh` (exit 0, 4/4 steps). (Note: the 4 individual bash scripts ran immediately prior to the final `NextAction` schema alignment; the post-alignment full `ingest/` workspace test run verified all 70 tests and all 69 ADR-VER-04 lines cleanly.)
- Not run / open: root workspace checks and `br sync --flush-only` remain scoped around concurrent sibling edits in `crates/fwaste-verify`, `crates/fwaste-core`, `crates/xtask`, and `.beads/issues.jsonl`; `BD-044`, `BD-140a`, `BD-045`, and `BD-047` remain open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### `fwaste-verify plan check`: the plan's registries, checked offline by the verifier (BD-008, in progress)

BD-008's deliverable names `fwaste-verify plan check`, and FWASTE-REF-540 and 541 point at it. The checks behind
GATE-REG-01 existed, but only as xtask code and its tests: the §51 gate extraction, the undefined-reference arm for
gates, refusal codes, KA rows and beads, and the Appendix K reader. The verifier, the tool an auditor runs on a
checkout, had none of them, and nothing checked §55.3's rule that only an `exit` gate due by a milestone may block it.

**Delivered capability** ([`plan.rs`](crates/fwaste-verify/src/plan.rs), [`lib.rs`](crates/fwaste-verify/src/lib.rs),
[`plan_check.rs`](crates/fwaste-verify/tests/plan_check.rs))
- **`fwaste-verify plan check [--plan <file>] [--as-of <t>]`** reads the plan (by default
  `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md` in the working directory) and checks three things:
  - §51 parses, and the compiled gate register (`fwaste_core::gates`) equals it row for row, so a stale or
    hand-edited generated table fails, naming the row and field;
  - every row whose on-fail column blocks a milestone (`Blocks M0`) is an `exit` gate due by that milestone. A cap
    gate never blocks its milestone, a review or monitor entry is never its prerequisite, and an exit cannot wait on
    a later gate (§55.3, ADR-VER-08). The 101 blocking rows pass;
  - every gate, refusal code, KA row and bead the plan names is defined: 158 gate rows, 248 refusal codes, 94 KA
    rows and 177 beads.

  It exits 0 with those counts. Otherwise it exits 8 with FWASTE-REF-541 naming each register or reference finding,
  and FWASTE-REF-540 for a classless row or a row that blocks a milestone it cannot, both at once when both apply.
- **One implementation.** The parsers moved from xtask into `fwaste_verify::plan`. xtask re-exports them for the
  generator and its tests, and the verifier's record checks take their gate classes, rungs and gate-id rule from
  the same module instead of their own copies. A record's gate id may no longer start or end with a hyphen.
  `RefCode` gains FWASTE-REF-540.
- **Tested through the real binary** on copies of the plan, each planted defect reported:
  - an undefined refusal code, KA row, bead and gate, each named once;
  - a §51 row edited away from the compiled register;
  - a classless gate row;
  - a row that blocks a milestone earlier than its own, and a cap gate that blocks one;
  - both refusal kinds at once;
  - six usage errors, each with a next action.
- **Verified** (self-run on the rch fleet; not independently verified): the `fwaste-verify` tests pass (the three
  `plan_check` tests among them), as do xtask's `gate_register`, `ka_register`, `gaterun` and library tests on the
  re-exported parsers. The workspace runs 382 passed, 0 failed, 1 ignored, with clippy `-D warnings` clean. Seven
  planted bugs, one per remote run and each reverted byte for byte, each fail a `plan_check` test:
  - a rung difference not compared;
  - a classless row filed under REF-541;
  - only the first refusal reaching the envelope;
  - no KA row counted as defined;
  - §51 never compared with the compiled register;
  - a cap gate allowed to block a milestone;
  - an exit allowed to wait on a later gate.

  The first run of the test found a real defect. The passing report lacked `kind: report`, so the binary's envelope
  check panicked and printed nothing; it is fixed.

**Does not claim.** GATE-REG-01's other arms: more than one active revision per id, a conflicting duplicate
formula, and a bead that depends on a later milestone's bead. Bead milestones are derived by the bead generator, and
a pass over its output finds no such dependency, but the verifier does not compute them. Nor §60.3's "wrong gate
dates". Eight beads close on a gate the register dates after the bead's own milestone (BD-005, BD-018, BD-136a,
BD-085, BD-087, BD-090, BD-111, BD-122). §55.3 explains three of them (BD-005, BD-087 and BD-122 must pass early
because earlier beads depend on them), but the register still carries the later date. Whether the register or the
beads should change is the owner's call, so these are reported rather than enforced.

### The e2e step runner and one log schema: `tests/e2e/harness.py`, `fwaste_verify::e2e` (BD-023, GATE-VERIFY-03, in progress)

ADR-VER-04 has every end-to-end step log one JSON line. A failing step must print its last envelope and the
refusal's next action, so the failure explains itself. Two gaps stood between that and GATE-VERIFY-03. First, the
schema check lived only inside the gate runner, and it took next actions only as strings. Ten test files log them in
the envelope's own `{kind, argv}` form, and five e2e scripts relay those lines (BD-018's, BD-031's, BD-032's,
BD-033's and BD-084a's); BD-030's bootstrap log uses the same form. `fwaste-gaterun e2e` would have refused any of
those logs with a step that has a next action. Second, no script had a step runner: each one re-implemented its
logging, and a failure printed a log tail rather than an envelope and a next action.

**Delivered capability** ([`e2e.rs`](crates/fwaste-verify/src/e2e.rs), [`harness.py`](tests/e2e/harness.py),
[`e2e_harness.rs`](crates/fwaste-cli/tests/e2e_harness.rs), [`bd-023.sh`](tests/e2e/gate-verify-03/bd-023.sh))
- **One log schema, in the verifier**: `fwaste_verify::e2e::check_steps` is the ADR-VER-04 check, which
  `fwaste-gaterun e2e` now uses. A next action is a non-empty command string, or the envelope's form: `kind` `cmd`
  with a non-empty `argv` of strings, or `kind` `human`, with an optional `why`. An unknown kind, an empty `cmd`, a
  non-string argument, an extra key or a bare number is refused (nine planted cases).
- **`python3 -I tests/e2e/harness.py step --gate … --bead … --step … [--expect N] [--timeout S] -- COMMAND…`**
  (standard library only). It runs the command once, in its own process group with a deadline. At the deadline it
  signals that group alone, and the step's exit is 124. It prints one ADR-VER-04 line: the run id, the step, the
  command, the exit, the SHA-256 of the command's stdout, the duration, and the envelope's refusal codes and next
  actions. A step passes on its expected exit, so a step that expects a refusal (`--expect 2`, say) passes on it.
  Otherwise it prints the failure, the last envelope exactly as the command printed it, and each next action (a
  `cmd` one as a shell line), and exits 8.
- **Tested against the real `fwaste` binary**:
  - A passing step's digest equals the envelope's own bytes.
  - A planted typo (`fwaste gate stats`) fails its step. It prints the envelope its digest names and "did you mean"
    `fwaste gate status`, and every printed next action then runs and exits 0.
  - A later-milestone verb is an expected refusal that logs FWASTE-REF-535.
  - `sleep 30` with a 1 s deadline is killed and reported.
  - A missing run id or command is a usage error.
  - Every logged line passes `check_steps`.
- **Verified** (self-run on the rch fleet; not independently verified): the `e2e_harness` tests pass (5) and the
  `gaterun` tests pass; the workspace runs 379 passed, 0 failed, 1 ignored, with clippy `-D warnings` clean. Five
  planted bugs, one per remote run and each reverted byte for byte, each fail a test: a `cmd` next action with an
  empty `argv` accepted, unknown keys in a next action accepted, the harness never killing a step past its deadline,
  a digest that is not the envelope's, and `--expect` ignored. `bash tests/e2e/gate-verify-03/bd-023.sh` passed,
  with four steps logged under one run id: the verb list (exit 0), the planted typo (exit 2, three next actions),
  the deadline (exit 124) and the expected refusal (exit 2, FWASTE-REF-535). Earlier attempts ended on rch fleet
  refusals: a worker whose rustc is older than the lockfile needs, and a source sync failure.

**Does not claim.** That every existing e2e script now uses the step runner: the scripts that wrap `cargo test`
still relay their tests' lines, and those lines now pass the shared schema. Scripts adopt the runner as they gain
CLI steps. Logs are not yet stored as CAS artifacts beside the receipts: that is the runner's record (BD-028) and the
CAS import (BD-015).

### The KA-to-module matrix, held to Appendix K.5, and the GATE-SCOPE-02 script (BD-025, in progress)

GATE-SCOPE-02 asks for two things at M0: the KA-to-module matrix under version control, and one
ticket-to-verifier trace (S2 → S3 → S7 → E124 card → receipt → `fwaste-verify`). The trace has run since BD-027
(`tests/e2e/bd-027/run.sh`). The matrix half was a column in `registries/ka.toml` that nothing checked against the
plan. Four of its rows were wrong: BD-024's bootstrap had read the oracle row's `OR-WST-01..05` and `06..08` as KA
rows, so KA-WST-01 sat in `fwaste-gym::oracle` instead of `fwaste-core::units`, and KA-WST-05, 06 and 08 there
instead of `fwaste-disposal::{airspace,cell}`.

**Delivered capability** ([`ka.rs`](crates/xtask/src/ka.rs), [`ka_register.rs`](crates/xtask/tests/ka_register.rs),
[`ka.toml`](registries/ka.toml), [`bd-025.sh`](tests/e2e/gate-scope-02/bd-025.sh))
- **`xtask::ka::k5_matrix`** reads Appendix K.5 from the plan: each table row's module and its KA rows, including
  en-dash ranges (`04–08`), revision notes (`16 (rev 2)`) and `(M2: 18, 33, 34)` parentheticals, plus the rows the
  "M2 adds" line names. Ids of other families (`KAT-W2`, `OR-WST-…`) and prose are not KA rows. It finds 87
  assignments, 76 at M1 and 11 at M2. A backward range, a row that is not two digits, a row assigned twice or an
  unclosed parenthesis is refused.
- **`matrix_findings`** holds the register equal to it: every row's module and milestone are K.5's assignment of its
  base row (a lettered row such as `61b` takes `61`'s), and every K.5 row is in the register. The four misassigned
  rows are fixed, and the register now has 0 findings. The test plants each kind of drift once and each is reported:
  the plan moves a row, the register moves a row's module or its milestone, a row leaves the register.
- **`tests/e2e/gate-scope-02/bd-025.sh`** runs both halves under one run id: the matrix test, then BD-027's trace
  (its independent node check of the E124 card and the trace through the real ledger and `fwaste-verify`).
- **Verified** (self-run on the rch fleet; not independently verified): the `ka_register` tests pass (14) and the
  workspace runs 379 passed, 0 failed, 1 ignored, with clippy `-D warnings` clean. Five planted bugs, one per remote
  run and each reverted byte for byte, each fail the matrix test: an `(M2: …)` parenthetical read as M1, a range
  read as its two ends, the "M2 adds" line ignored, a milestone difference not reported, and a row assigned twice
  accepted. `bash tests/e2e/gate-scope-02/bd-025.sh` passed. It ran the matrix leg, then BD-027's node card check and
  its 8 trace steps, all under one run id. Two earlier attempts ended on rch fleet refusals.

**Does not claim.** That the modules exist: K.5 names `fwaste-disposal`, `fwaste-gym` and other M1 crates that are
not built yet. The check pins the assignment, so a module that moves must move in the plan and the register
together. The trace is still the BD-027 fixture, not a `fwaste` verb, until the M1 modules replace it. GATE-SCOPE-02
needs a record from the independent gate runner before it counts.

### Safety policy and qualification matrix, executable: `xtask check-safety-policy` and `check-stack-lock` (BD-009, in progress)

ADR-SUB-07 makes memory safety and release executable boundaries. Every FrankenWaste production crate forbids
`unsafe`; the native and unsafe code underneath is inventoried per closure and reviewed; GitHub Actions is not used.
GATE-SUB-SAFE-01, an M0 exit gate, fails on a planted `unsafe` block, an unadmitted native linked dependency or a
workflow file, and wants the upstream unsafe boundary listed with its reviewer. Nothing checked any of that: the
workspace lint was set, but no gate would have noticed a crate dropping it, a new C build in the closure, or a
`.github/workflows` file.

**Delivered capability** ([`safety.rs`](crates/xtask/src/safety.rs),
[`boundaries.toml`](registries/boundaries.toml), [`safety_policy.rs`](crates/xtask/tests/safety_policy.rs))
- **`cargo xtask check-safety-policy [--root DIR]`** prints one JSON report and exits 0 only with no finding (3
  otherwise). It checks each closure `registries/scope.toml` admits by the milestone and has a manifest (`main` and
  `ingest` at M0), with four kinds of finding:
  - `forbid-unsafe`: a workspace without `[workspace.lints.rust] unsafe_code = "forbid"`, or a member crate that
    does not inherit it or sets `[lints.rust]` itself. Cargo hands the lint to rustc as `-F unsafe_code`; the test
    compiles a planted `unsafe` block, an `unsafe fn` and an `#[allow(unsafe_code)]` escape under that flag, and
    each fails to compile.
  - `no-workflows`: any file under `.github/workflows/`, nested ones included.
  - `native-inventoried`: a package the closure's resolved graph builds natively (it declares `links`, or its
    resolved build dependencies include `cc`, `cmake`, `pkg-config` or `bindgen`) without a `native` row, a Consume
    substrate (`asupersync` in `main`, `fsqlite` in `ingest`) without an `unsafe` row, or a stale row.
  - `boundary-reviewed`: a row without its reviewer and review date.
- **The inventory**, `registries/boundaries.toml`, has 8 rows, from `cargo metadata` and a source read of the locked
  versions. In `main`: `asupersync` 0.7.0 (its root denies `unsafe_code`; 31 files opt out) and
  `wasm-bindgen-shared` (`links`, reached only on wasm32). In `ingest`: `fsqlite` 0.5.1 (unsafe in `fsqlite-vfs`,
  `-core` and `-mvcc`, carrying `asupersync` 0.6.2), `blake3` (SIMD assembly and NEON C through `cc`), `psm`
  (stack-switching assembly), `stacker` (C on Windows only), `iana-time-zone-haiku` (C++ on Haiku only) and
  `wasm-bindgen-shared`. A `cc` build dependency that the resolve does not enable, such as `signal-hook`'s, does not
  count.
- **`franken-stack.lock` and `cargo xtask check-stack-lock [--root DIR]`** (ADR-SUB-06, plan H.6; GATE-SUB-QUAL-01's
  structural arm). The file holds one row per admitted Consume pin: `asupersync =0.7.0` in `main` and
  `fsqlite =0.5.1` in `ingest`. The check binds each row to what the build consumes. Its version must be the one
  `scope.toml` pins, and its checksum the closure's `Cargo.lock`. Its commit must be the one the published crate's
  `.cargo_vcs_info.json` names. Every workspace member that declares the crate must use its `default-features` and
  feature set. Its consumer command must be reachable: `fwaste effect status <key>` is a registered verb, and
  `fwaste-mirror import-warc <warc>` a binary the `ingest` closure builds. Today must fall within its verification
  window. The eighth condition, `qualified`, needs a passing GATE-SUB-QUAL-01 record from the gate runner, so the
  check reports it `unproven` and exits 3; it never reports the matrix qualified on its own.
- **A finding the commit check surfaced**: the plan's observed asupersync pin (`1b6db0c1`, §45.2 and H.6) came from
  a source read of the upstream repository. The published 0.7.0 the workspace consumes was built from `d6364ac4`,
  and the row records that commit. The 90-day expiry is a proposal, and `fsqlite`'s fallback is recorded as not
  stated: the plan names one only for asupersync. Both are the owner's to set.
- **Where the gates stand**: GATE-SUB-SAFE-01 passes three arms on this repository. The fourth fails, by design. No
  row has a reviewer, because reviewing a boundary is a person's job; the check names each unreviewed row, and the
  gate passes once the owner fills them in. GATE-SUB-QUAL-01's structural conditions pass; qualification waits on the
  runner.
- **Verified** (self-run on the rch fleet; not independently verified): the `safety_policy` and `stack_lock` tests
  pass in the workspace run (373 passed, 0 failed, 1 ignored; ovh-a), and workspace clippy with `-D warnings` is
  clean. All 18 planted bugs were caught, one per remote run and each reverted byte for byte: 11 in the safety arms
  (lint inheritance, workflow files, native detection, stale and duplicate rows, reviewer and date) and 7 in the
  stack-lock conditions (row set, version, checksum, commit, features, consumer, window).

**Does not claim.** That a dependency without `links` or a native build dependency is free of `unsafe` code: the
inventory covers the boundaries ADR-SUB-07 names, not a crate-by-crate audit of the closure. That any pin is
qualified: GATE-SUB-QUAL-01 needs the consumer binary reproduced from the locked closure, one runtime identity, and
real cancellation and a durable retry through the consumer command. That takes runs from the gate runner, and
`fwaste effect status` is not built. The FA and material-worker rows (Worker posture) come with their closures. dsr
job registration is the owner's.

### `fwaste gate status`, every id the plan names defined, and the runner registers every milestone (BD-008, in progress)

Slice 1 checked the plan's gate references against the register and gave the verifier a milestone view. Three gaps
remained: GATE-REG-01 asks for 0 undefined references in every registry; the gate runner still had the
two-character milestone check the verifier dropped; and §50.4's `fwaste gate status`, the agent's view of the same
records, did not run.

**Delivered capability** ([`plan_refs.rs`](crates/xtask/src/plan_refs.rs),
[`gaterun.rs`](crates/xtask/src/gaterun.rs), [`run.rs`](crates/fwaste-cli/src/run.rs),
[`gate_register.rs`](crates/xtask/tests/gate_register.rs), [`gate_status.rs`](crates/fwaste-cli/tests/gate_status.rs),
[`gate_status_records.rs`](crates/xtask/tests/gate_status_records.rs))
- **`fwaste gate status [--milestone <m>] [--records <dir> --trust <file>]`** runs (24 verbs built). It is the
  verifier's view on the agent surface: the register, or one milestone's rows, and with records, which exit rows have
  a record that counts. The test signs a real Ed25519 record for each of M0's 21 exit rows. M0 is then `closable`,
  and an extra record that calls GATE-SURF-01 a cap gate is rejected and does not change that. With one row failing
  instead, or missing, or with records signed by a key the trust file does not hold, M0 is not closable. Usage
  errors exit 2 with the command that runs. The signed-record test lives in xtask and runs the verb in-process
  through `fwaste_cli::run`, the function the binary calls: GATE-SCOPE-01 keeps `ed25519-dalek` out of the CLI,
  even as a dev-dependency (a first draft added one, and the workspace's own allowlist test refused it).
- **The rest of the undefined-reference arm**: every `REF-…`/`FWASTE-REF-…` code the plan names is in
  `fwaste_core::registry` (248 codes); every `KA-WST-…` row, or its short form `KA-61b`, is in
  `registries/ka.toml`; every `BD-…` id is a row of the §57 bead table (177 beads). The plan has 0 undefined. Planted
  ones are reported once each, with their line. So is a bead row outside §57, which defines nothing. An id is read
  only where it starts a word, so `XREF-999` and `REF-5000` are not ids.
- **The runner registers every milestone**: `fwaste-gaterun`'s `commands.json` accepted only `M0`–`M9`, so no
  command could be registered for an M1.5, Week 1 or standing gate (GATE-KILL-01, GATE-DATA-01, GATE-FIELD-02). It
  now accepts the register's milestones. A gate's own command (`gate:<id>`) must also carry a class, rung and
  milestone that are a row of the register: otherwise every record it signed would be refused later (REF-536). An
  unregistered gate's command is refused, naming the register.
- **Verified** (self-run on the rch fleet; not independently verified): workspace clippy with `-D warnings` clean,
  and `cargo test --workspace` 373 passed, 0 failed, 1 ignored (ovh-a). Planted bugs, one per remote run and each
  reverted byte for byte: round 57 caught 8 of 9 (five in `plan_refs`, the register-row check, and `gate status`
  ignoring its records or `--milestone`). The milestone check survived it: only a `gate:` command carried a bad
  milestone, and the register-row check refused that anyway. The test now plants bad milestones on `ka:`, `e2e:`
  and `monitor:` commands; round 58 caught that bug, a milestone made closable whatever its records, and `gate
  status` ignoring its records under the moved test.

**Does not claim.** GATE-REG-01's other arms: one active revision per id across registries, conflicting duplicate
formulas, milestone self-dependencies, and `fwaste-verify plan check` itself. Only `gate:` commands are held to the
register at registration time; `ka:`, `e2e:` and `monitor:` records are checked when a record is verified. The
signed-record path is exercised in-process, not through the `fwaste` binary; the binary is exercised for the
register listing and the usage errors.

### WP-05 M0 completion: `BD-042` (`QuantitySet` & `CapacityEnvelope` staleness), `BD-043` (TX `AS-187`, CA `SWIS`/`RDRS`, `KA-WST-76`, MVC-0 `TwinCard`s), and live WP-05 CLI wiring in `fwaste-mirror` (in progress)

Completed the remaining M0 WP-05 code beads inside the isolated `ingest/` workspace (`fwaste-ingest::compile` + `fwaste-mirror`, preserving `GATE-SCOPE-01` ≤ 2 ingest crates) and wired all five WP-05 twin subcommands live into the `fwaste-mirror` binary.

**BD-042 (`QuantitySet` compiler & `CapacityEnvelope` staleness)**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/quantity_set.rs`](ingest/crates/fwaste-ingest/src/compile/quantity_set.rs): `SetSemantics` / `SetInterpretation` enforcing `ADR-CLAIM-05` (`FWASTE-REF-213` refusing direct intersection of statistical intervals or differing assumption sets, with safe `FusionRule::{UnionHull, ModelIndexed, DeclaredMixture}` alternatives), `QuantitySet` with `SetResult::{SingleMember, Intersection, EmptyContradiction, Fused}` (`FWASTE-REF-904` carrying all conflicting members on empty intersection; `FWASTE-REF-230` on point requests), `CoverageTier` enforcing `ADR-TWIN-02`'s third-lineage requirement (`StateCumulative` / `PermitDocument` / `DemDifference`) for `DecisionGrade` remaining capacity, `CapacityEnvelope` with duplicate-event-id guards, non-negative capacity checks, bitemporal `INV-P13` event application, and proportional staleness widening (`ADR-TWIN-14`, `KA-WST-89`), `ProcurementTask` (`ADR-TWIN-16`, boundary `FWASTE-REF-408`), `check_capacity_wording` (`FWASTE-REF-492`), and `check_prospective_twin_registration` (`INV-P4`, `FWASTE-REF-206`).
- Added [`ingest/crates/fwaste-ingest/tests/bd_042_quantity_set.rs`](ingest/crates/fwaste-ingest/tests/bd_042_quantity_set.rs) (`KA-WST-64/64b/64c/65/89`, `REF-213/904/492/230/251`, boundary `REF-408`, third-lineage `DecisionGrade`, 32-case shrinking `proptest!` for `INV-P4` & `INV-P13`) and executable [`tests/e2e/bd-042/run.sh`](tests/e2e/bd-042/run.sh).

**BD-043 (TX `AS-187` & CA `SWIS`/`RDRS` adapters, `KA-WST-66`/`KA-WST-76`, MVC-0 `TwinCard`s) + `fwaste-mirror` CLI wiring**
- Implemented [`ingest/crates/fwaste-ingest/src/compile/adapters.rs`](ingest/crates/fwaste-ingest/src/compile/adapters.rs): exact NIST `metric_tonnes_to_short_tons` (`KA-WST-66`), `parse_tx_as187_csv` (zero `f64` on wire, TX 2-dp uncertainty via `ADR-DATA-03` Rule 5), `parse_ca_swis_export` (reusing `parse_swis_with_dialect` for UTF-16LE no-BOM + shifted header after `"ZIP Code"` + `OPEN-TWIN-1` `[0.40, 0.90]` st/cy AUF default), `diff_swis_snapshots` (`KA-WST-89` weekly diff), `parse_ca_rdrs_csv` + `aggregate_rdrs_annual_st` (rejecting duplicate quarters), `evaluate_ca_bench_ka76` (Units Restatement rev 2: `n = 21`, `p10 = 0.33`, `p50 = 0.78 st/cy`, `p90 = 1.07`, `95/136` robust pairs, `3/20` empty intersections, explicitly refusing stale rev 1 and metric `"t/cy"`), and `compile_mvc0_twin_card` (`TwinCard` carrying `NoClaimFlags::NONE`, `FWASTE-REF-492`-checked summary, boundary `FWASTE-REF-231` staleness propagation, and bitemporal `INV-P13` invariance).
- Wired 5 live WP-05 subcommands into [`ingest/crates/fwaste-mirror/src/lib.rs`](ingest/crates/fwaste-mirror/src/lib.rs): `twin-crosswalk`, `twin-owner-resolve`, `twin-cumulative`, `twin-parse-tx`, and `twin-parse-ca` (strict mutual-exclusion and paired `--as-of`/`--max-age-days` validation).
- Added [`ingest/crates/fwaste-ingest/tests/bd_043_tx_ca_cards.rs`](ingest/crates/fwaste-ingest/tests/bd_043_tx_ca_cards.rs) (3/3 incl. 32-case shrinking `proptest!` for `INV-P13` on full `TwinCard`s), `cli_end_to_end_wp05_twin_subcommands` in [`ingest/crates/fwaste-mirror/tests/mirror_cli.rs`](ingest/crates/fwaste-mirror/tests/mirror_cli.rs) (5/5), and executable [`tests/e2e/bd-043/run.sh`](tests/e2e/bd-043/run.sh).

**Verification & honesty**
- `rustfmt --edition 2024` + `cargo fmt --manifest-path ingest/Cargo.toml -p fwaste-ingest -p fwaste-mirror --check` + `bash -n` on `tests/e2e/bd-042/run.sh` & `tests/e2e/bd-043/run.sh`: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`, `ovh-a`): `clippy --manifest-path ingest/Cargo.toml --workspace --all-targets -- -D warnings` (0 warnings); `cargo test --manifest-path ingest/Cargo.toml --workspace` (59 passed, 0 failed: `fwaste-ingest` 54, `fwaste-mirror` 5).
- Live E2E scripts (`FWASTE_CARGO_TOOLCHAIN=+1.100.0`): `bash tests/e2e/bd-042/run.sh` (exit 0, 4/4 ADR-VER-04 steps logged) and `bash tests/e2e/bd-043/run.sh` (exit 0, 8/8 ADR-VER-04 steps logged incl. live `fwaste-mirror` CLI binary invocations).
- Not run / open: root workspace checks and `br sync --flush-only` remain scoped around concurrent sibling edits in `xtask` / `registries/` / `fwaste-cli`; `BD-042` and `BD-043` remain open pending upstream gate closures, independent `fwaste-gaterun` `GateRecord` runs, and `BD-022` audit closure (ADR-VER-05).

### Fresh-eyes `BD-018` audit fixes + WP-05 twin compile spine: `BD-040` (`GATE-TWIN-02`), `BD-046` (`C024`), and `BD-041` (`GATE-TWIN-07`, `KA-WST-63`, `KA-WST-92`, in progress)

Two fresh-eyes audit passes caught and fixed 5 real bugs in `fwaste-ledger::bitemporal` (`0d3614a`) and 6 edge-case hazards in the new WP-05 twin compilation spine, closing three major M0 gaps inside the isolated `ingest/` workspace (`fwaste-ingest::compile`, zero new crates — `GATE-SCOPE-01` ≤ 2 crates preserved).

**Pass-1 audit fixes (`fwaste-ledger::bitemporal`, `BD-018`)**
- Refused embedded blank lines (`\n\n`) inside committed `revisions.jsonl` with `FWASTE-REF-536` instead of silently skipping them during `RevisionStore::open`.
- Deduplicated monotonicity validation into `RevisionStore::check_monotonic` (shared by `append` and `record_in_memory`).
- Validated every `val_obs` observation in `calibrate_observations`: refused validation observations overlapping `cal_window` with `FWASTE-REF-207` (even when absent from `cal_obs`), rejected out-of-window validation cells, and rejected partially overlapping valid-time intervals within `cal_obs` (preventing double-counting).
- Bound `witness_seq`, `witness_root`, and `witness_tx_time` into `ForecastSummary` inside `read_across_stores` so `snapshot_digest` commits to forecast registration witnesses.
- Added regression tests for all 5 fixes in [`crates/fwaste-ledger/tests/gate_data_02.rs`](crates/fwaste-ledger/tests/gate_data_02.rs) and bumped `STEPS=6` in [`tests/e2e/gate-data-02/bd-018.sh`](tests/e2e/gate-data-02/bd-018.sh).

**WP-05 Twin compile spine ([`ingest/crates/fwaste-ingest/src/compile/`](ingest/crates/fwaste-ingest/src/compile/mod.rs))**
- **BD-040 (`GATE-TWIN-02`) — Identity spine ([`compile/identity.rs`](ingest/crates/fwaste-ingest/src/compile/identity.rs)):** Full `ADR-TWIN-07/08` entity model (`Site`, `Unit`, `RegRecord`, `LegalEntity`, `Event`, `Node`), separately sourced `GeometryClaim`s (never unioned), `IdentityGrade::{A,B,C,U}`, typed `IdentityRelation` and `SupportLevel` (review A16), reversible bitemporal splits (`FWASTE-REF-208` on backdated splits), `INV-TWIN-4` (`FWASTE-REF-900` below Grade B without review), `FWASTE-REF-255` (refusing parcel/candidate geometry certification and site-level crosswalks used for unit-level mass pooling), `FWASTE-REF-903` coordinate defects, boundary `FWASTE-REF-231` staleness propagation, and the LMOP ↔ GHGRP Grade-A crosswalk compiler (downgrading duplicated regulatory IDs to Grade-C `CandidateMatch` for review).
- **BD-046 (`C024`) — Owner alias table with dated edges ([`compile/owners.rs`](ingest/crates/fwaste-ingest/src/compile/owners.rs)):** Canonical North American waste-operator alias catalog with NFKC normalization, public-department guard (preventing `"WASTE MANAGEMENT"` from hijacking county/city waste departments while preserving WM corporate DBAs), dated corporate decree/8-K override edges (`ADS → WM` / `GFL`, `WCA → GFL`, `US Ecology → RSG`), bitemporal `owners_as_of(site, valid_date, known_at)` (`INV-P13`), and coverage evaluator reproducing `C024` (46/57 = 80.70% ~81% CA A/B sites).
- **BD-041 (`GATE-TWIN-07`, `KA-WST-63`, `KA-WST-92`) — Cumulative `W(t) = hist ∪ annual` & interval `R`/`Life` ([`compile/cumulative.rs`](ingest/crates/fwaste-ingest/src/compile/cumulative.rs)):** Exact rational `RationalInterval` and wire-safe `QuantityInterval` (`FWASTE-REF-230` on point requests, `INV-TWIN-1`), `FWASTE-REF-260` on hist-only paths (including `&[]` bypasses alongside historic rows), exact deduplication of identical `(facility_id, year)` rows + quarantine of disagreeing duplicates into `[min, max]` intervals and `DuplicateYearDisagreement` contradictions (never resolved with `max`, `ADR-TWIN-13`/E609), exact interval `R = C − W` and `Life = R / A` (`INV-TWIN-2`), `INV-TWIN-3` (`FWASTE-REF-251`), `INV-TWIN-7` (`FWASTE-REF-907`), `FWASTE-REF-110/232/901/902/904/905/906`, boundary `FWASTE-REF-408` (`TaskValue::ProcurementPriority` & shared-latent EVSI refusal), and the TX 54-site joined-bench evaluator (`C013`/`C014`/`KA-WST-92`).
- Added [`ingest/crates/fwaste-ingest/tests/gate_twin_02_bd040.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_02_bd040.rs) (1,125 GHGRP × 2,641 LMOP crosswalk reproducing 1,120/1,125 = 99.56% / 99.6% Grade-A recall, `REF-900`/`255`/`903`/`231`, 57-site CA `C024` 46/57 = 80.70%, 32-case `proptest!` shrinking `INV-TWIN-4` & `INV-P13`), [`ingest/crates/fwaste-ingest/tests/gate_twin_07_bd041.rs`](ingest/crates/fwaste-ingest/tests/gate_twin_07_bd041.rs) (`KA-WST-63/64/64b/64c/65`, `REF-260/901/902/904/905/907/251/230/232/110/906/408`, 54-site TX bench moving `1.26` hist-only refused `REF-260` → `1.0150` union median with IQR `0.71–1.29` and 2 `NegativeRemaining` contradictions, 32-case `proptest!` shrinking duplicate quarantine & interval soundness), and executable [`tests/e2e/gate-twin-02/bd-040.sh`](tests/e2e/gate-twin-02/bd-040.sh) & [`tests/e2e/gate-twin-07/bd-041.sh`](tests/e2e/gate-twin-07/bd-041.sh).

**Verification & honesty**
- `rustfmt --edition 2024` + `cargo fmt --manifest-path ingest/Cargo.toml -p fwaste-ingest -p fwaste-mirror --check` + `bash -n` on all 3 E2E scripts: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`):
  - Root `fwaste-ledger`: `clippy --all-targets -- -D warnings` (0 warnings on `hz2`); `cargo test -p fwaste-ledger` (51 passed, 0 failed on `vmi1227854`, incl. `gate_data_02` 4/4).
  - Ingest workspace (`--manifest-path ingest/Cargo.toml`): `clippy --workspace --all-targets -- -D warnings` (0 warnings on `vmi1152480`); `cargo test --workspace` (52 passed, 0 failed on `hz2`: `fwaste-ingest` 48 incl. `gate_twin_02_bd040` 4/4 & `gate_twin_07_bd041` 4/4, `fwaste-mirror` 4).
- Not run / open: root `--workspace` clippy/test, `doc_commands`, and `br sync --flush-only` were scoped around concurrent sibling edits in `xtask` / `registries/` / `fwaste-cli`; live shell execution of `bd-040.sh` / `bd-041.sh` (which wrap the verified Rust harnesses) was not run separately; `BD-018`, `BD-040`, `BD-041`, and `BD-046` stay open (`in_progress`) pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### Fresh-eyes `GATE-CLAIM-01` & CLI hardening + `BD-018` bitemporal `as-known-at` reads across stores (`GATE-DATA-02`, in progress)

Two further fresh-eyes audit passes caught and fixed real `GATE-CLAIM-01` and CLI edge-case bugs, and delivered `BD-018` (`GATE-DATA-02`: bitemporal `as-known-at` reads across the journal, forecast registry, and an append-only crash-recoverable observation revision store).

**Audit fixes (`fwaste-wire`, `fwaste-cli`)**
- **`GATE-CLAIM-01` zero-bare-number compliance in [`crates/fwaste-cli/src/units.rs`](crates/fwaste-cli/src/units.rs).** Converted `density_claim` numeric strings (`value`, `uncertainty_low`, `uncertainty_high`) inside `"kind": "value"` envelopes into typed `Exact` / `Representation::Interval` objects (`density`, `uncertainty`) so `fwaste_wire::claimcheck::check_envelope` passes with 0 bare-number violations; failed closed with `FWASTE-REF-103` when a density claim has an unrecognized mass basis; wired `claimcheck::check_envelope` into every CLI integration test harness (`authz_cli`, `robot_docs_bd032`, `triage_doctor_bd031`, `wastedb_cli`).
- **`GATE-CLAIM-01` schema-report false positive in [`crates/fwaste-wire/src/claimcheck.rs`](crates/fwaste-wire/src/claimcheck.rs).** Wiring `claimcheck` into `robot_docs_bd032` exposed a false positive where draft 2020-12 JSON Schema objects inside `report` envelopes (`fwaste robot-docs schema`, specifically `WireRefusal`'s `evidence` property) were misread as incomplete domain claims. `check_result` now recognizes authentic `$schema` subtrees inside non-claim `report`/`job` envelopes while preserving strict checks (and adding a regression test proving spoofed `$schema` in a `"kind": "value"` claim cannot bypass).
- **CLI hardening ([`triage.rs`](crates/fwaste-cli/src/triage.rs), [`gate_cmd.rs`](crates/fwaste-cli/src/gate_cmd.rs), [`wastedb_cmd.rs`](crates/fwaste-cli/src/wastedb_cmd.rs)).** Preserved `--as-known-at <cut>` in triage's rank-1 `fwaste forecast show` next action when `--as-of` was passed (`INV-P13`); ensured active integrity holds take Rank 1 without dropping unresolved forecasts or duplicating actions; reported bootstrap closure bundles (`evidence/bootstrap/*/MANIFEST.sha256`) in `fwaste doctor`; failed closed on unreadable `FWASTE_MIRROR_ROOT`; tightened `FWASTE_SEALER_URL` host+port validation (rejecting `https://:8080`, etc.); treated empty `FWASTE_WASTEDB_*` env vars consistently as unset.

**BD-018 (`GATE-DATA-02`): Bitemporal `as-known-at` reads across stores**
- Added [`RefCode::Ref207`](crates/fwaste-core/src/refusal.rs) (`Calibration and validation share a path`) and [`RefCode::Ref208`](crates/fwaste-core/src/refusal.rs) (`Backdated knowledge path in calibration`) backed directly by `fwaste_core::registry`.
- Implemented [`crates/fwaste-ledger/src/bitemporal.rs`](crates/fwaste-ledger/src/bitemporal.rs): `BitemporalCut`, `RevisionStore` (append-only SHA-256-framed canonical JSONL with torn-tail crash recovery, tamper detection `FWASTE-REF-536`, `INV-TWIN-8` non-admitted revision isolation, and `FWASTE-REF-208` refusal on backdated appends), `read_across_stores` (unified `CrossStoreSnapshot` across journal, forecast registry, and revision store with deterministic `snapshot_digest`), `calibrate_as_known_at` / `calibrate_observations` (exact rational `Ratio` calibration enforcing `FWASTE-REF-207` on overlapping windows/sub-intervals and `FWASTE-REF-208` on post-cut look-ahead leakage), and `register_prospective_at_cut` (unchanged `FWASTE-REF-206` boundary propagation).
- Added [`crates/fwaste-ledger/tests/gate_data_02.rs`](crates/fwaste-ledger/tests/gate_data_02.rs) (unit refusals `REF-207`/`208`, boundary `REF-206`, 32-case `proptest!` shrinking `INV-P13` across multi-store timelines + planted leak caught with `REF-208`, torn-tail recovery + tamper detection + `INV-TWIN-8`, M0 fixture end-to-end, ADR-VER-04 JSON logs) and executable [`tests/e2e/gate-data-02/bd-018.sh`](tests/e2e/gate-data-02/bd-018.sh).

**Verification & honesty**
- `rustfmt --edition 2024 --check` on all 14 touched Rust files: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`, `ts1`): `clippy -p fwaste-wire -p fwaste-core -p fwaste-ledger -p fwaste-cli --all-targets -- -D warnings` (0 warnings); `cargo test -p fwaste-wire -p fwaste-core -p fwaste-ledger -p fwaste-cli` (205 passed, 0 failed — `fwaste-cli` 46, `fwaste-core` 81, `fwaste-ledger` 51 incl. `gate_data_02` 4/4, `fwaste-wire` 27).
- Not run / open: root `--workspace` clippy/test and `br sync --flush-only` were scoped around concurrent sibling edits in `xtask` / `registries/` / `run.rs`; `BD-018`, `BD-031`, `BD-013`, and `BD-055` stay open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### The gate register, and which gates a milestone still owes: `fwaste-verify gates` (BD-008, in progress)

§60.3 makes `registries/*.toml` the one definition of each gate, and GATE-REG-01 (an M0 exit gate) checks the plan's
registries. Refusals, verbs and KA rows had registries; gates lived only in §51's tables. So nothing outside the bead
generator knew a gate's class, rung or milestone. A runner record could claim any class for any gate, and no tool
could say which of a milestone's exit gates were still unrecorded.

**Delivered capability** ([`gates.rs`](crates/xtask/src/gates.rs), [`registries/gates.toml`](registries/gates.toml),
[`gates.rs`](crates/fwaste-core/src/gates.rs), [`gate_register.rs`](crates/xtask/tests/gate_register.rs),
[`milestone_gates.rs`](crates/fwaste-verify/tests/milestone_gates.rs))
- **`registries/gates.toml`**: all 158 rows of §51 with their arm, section, class, rung, milestone, pass arithmetic
  and on-fail consequence. The counts are 101 exit, 52 cap, 2 review and 3 monitor. `fwaste_core::gates` serves the
  same rows compiled in. Until the registry compiler exists, the plan stays the source: `xtask::gates` extracts §51,
  and a test fails while either file differs, printing the regenerated file (the refusal registry's pattern).
- **Milestones from the gates' own definitions**: `**GATE-SURF-01 (M0; new).**`, inline ones such as
  `**GATE-KILL-01 (M1.5)**`, arm labels (`M0 arm`), and labels the definition dates (`M1 dry run`). Otherwise a row
  takes its §51 group's milestone. These are the bead generator's rules; on the generator's own output they agree
  for all 153 gates it files under a milestone. The exception is GATE-DATA-01, which is `Week 1` in the register;
  the generator files Week 1 under M0, and `gates --milestone M0` includes it.
- **Defects refused**: a class outside ADR-VER-08's four, a rung outside ADR-VER-01's seven, a gate registered
  twice, a row missing a cell, an empty section, pass or fail, a malformed id, and a §51.5 row with no milestone.
  Each is planted in a copy of the plan and reported. Every `GATE-…` id the plan names is registered (0 undefined;
  a planted one is reported with its line). A family such as `GATE-SUB-*` stands for its registered members and is
  reported only when it has none (a planted `GATE-NOPE-*` is).
- **Records held to the register**: `fwaste-verify record`, `beads audit` and `gates` now check a record's class,
  rung and milestone against the register (`verify_registered`). A runner-signed record that calls GATE-SURF-01 a cap
  gate, gives GATE-CORE-01 the wrong rung or dates GATE-STREAM-01 to M0 is FWASTE-REF-536. A record names no arm;
  no two rows of one gate share class, rung and milestone, so those select it.
- **A fix on the way**: the record body check accepted only two-character milestones (`M0`–`M9`), so a genuine
  record for an M1.5, Week 1 or standing gate would have been refused. It now accepts the register's milestones.
- **`fwaste-verify gates [--milestone <m>] [--records <dir> --trust <file>]`** lists the register, or one
  milestone's rows. With records, every record under `<dir>` is checked against the trust file and the register. For
  each row it shows the records that count; it lists those that verify but do not count (failed,
  `pass_self_verified`) and those rejected, with why. A milestone is `closable` when every exit row has a record that
  counts. M0 has 25 rows, 21 of them exit gates, as the bead generator lists them.
- **A runner test moved to a real gate**: `fwaste-gaterun`'s binary test signed records for a fictional
  `GATE-TEST-01`, and `fwaste-verify record` now refuses a record for a gate the register lacks. The test now
  signs for GATE-CORE-01, whose register row (exit, rung KA, M0) is what it signs; nothing else changed.
- **Verified** on rch workers (self-run; not independently verified): `xtask` lib 19 and `gate_register` 4 pass (ts1);
  every `fwaste-verify` and `fwaste-core` test passes, `milestone_gates` 3 and `beads_audit` 2 (plus the
  repository audit, ignored where `.beads/` is not synced) (vmi1153651); `gaterun` 16 pass (vmi1227854; rch reported its completion unconfirmed, and the log holds the full result); workspace
  `clippy --all-targets -D warnings` is clean (ovh-a); the workspace test run passed 348, with 1 ignored and 1
  failure, the runner test above, before its fix. Ten bugs planted one at a time were each caught and the
  sources restored byte for byte. One survived at first: preferring a definition-shaped mention in §50–54 over
  the gate's own definition. The plan never puts such a mention first, so a planted one now pins it.

**Does not claim.** Undefined references are checked for gate ids only, not yet for refusal codes, KA rows or beads.
GATE-REG-01's other arms are not here: one active revision per id across all registries (the
KA register checks its own), conflicting duplicate formulas, and milestone self-dependencies. A bead that closes on
a later milestone's gate needs the bead table's arm and harness distinctions, which the generator models.
`fwaste-verify plan check` itself is not built: it needs the compiled registry the verifier can read without a TOML
parser. No gate has a record yet, so every milestone shows 0 exit gates recorded.

### Fresh-eyes audit fixes + `BD-031` bare `fwaste` triage & `fwaste doctor` + live `wastedb` `--density` wiring (`BUILT`: 21 → 23 verbs, in progress)

Two further fresh-eyes audit passes over `fwaste-cli` (`0d399f2`) caught and fixed 12 real bugs/gaps, closed the missing `GATE-SURF-01` triage arm (`BD-031`) with bare `fwaste` (`triage`) and `fwaste doctor`, and wired W0 `wastedb` density priors live into `fwaste units convert --density <claim>`.

**Audit fixes (Pass 1 + Pass 2)**
- **`crates/fwaste-cli/src/run.rs`.** Stopped raw `--mandate` filesystem paths from leaking into `Envelope.mandate` across all 11 early-return/refusal/load paths (`Envelope.mandate` now carries only parsed Charter mandate IDs, else `null`); rejected contradictory `--plan` + `--commit` flags (exit 2); validated `sha256:<64-lowercase-hex>` format and stamped `Envelope.plan_digest` on `SimCommit` calls passing Sim authz; updated stale module and world doc comments.
- **`crates/fwaste-cli/src/wastedb_cmd.rs`.** Replaced tautological self-comparison in `bundle_check()` with independent `Sha256` recomputation of `bundle_digest` + optional `FWASTE_WASTEDB_EXPECTED_BUNDLE` / `FWASTE_WASTEDB_EXPECTED_SIDECAR` pin checks and fail-closed `FWASTE-REF-513` (exit 8) when `sidecar_share_bps > 4000`; computed exact `Ratio` closure sums in `query --closure` instead of hardcoding `"1"`; propagated `mrf_remove_paper_oracle` errors instead of swallowing them with `.ok()`.
- **`crates/fwaste-cli/src/docs.rs`.** Derived `robot-docs study` `key_refusals` directly from `fwaste_core::registry::lookup` (`ADR-SURF-01`) instead of hand-maintained exit/description rows; added bare `fwaste` and `fwaste doctor` to `robot-docs tour`.
- **Regression tests.** Added negative/edge-case tests in [`crates/fwaste-cli/tests/authz_cli.rs`](crates/fwaste-cli/tests/authz_cli.rs) (invalid `--world`, empty `--principal`, `--plan`+`--commit`, missing/malformed mandate with zero path leakage, `SimCommit` `plan_digest` validation) and [`crates/fwaste-cli/tests/wastedb_cli.rs`](crates/fwaste-cli/tests/wastedb_cli.rs) (over-40% sidecar cap and bundle-pin mismatch failing closed with `FWASTE-REF-513` exit 8).

**BD-031 (`GATE-SURF-01` triage arm): bare `fwaste` (`triage`) + `fwaste doctor`**
- Added [`crates/fwaste-cli/src/triage.rs`](crates/fwaste-cli/src/triage.rs) and wired `"triage"` and `"doctor"` into `BUILT` (21 → 23 M0 verbs):
  - Bare `fwaste` (`triage`, `ADR-SURF-03`) runs in ~8 ms (budget ≤ 1000 ms), emits bitwise-deterministic `FMT-ENV-1` JSON with `world`, `mandate`, `season`, `holds`, `open_obligations_due`, `forecasts_awaiting_resolution` (bitemporally cut at `--as-of` when `FWASTE_TRIAGE_LEDGER` is set, `INV-P13`), `quarantined_policies`, `wastedb` health, and 3 highest-value runnable `next_actions` explicitly labelled with the `ProcurementPriority` heuristic (`ADR-DECIDE-07`), while propagating context refusals (`REF-305`, `REF-306`, ledger/explicit `wastedb` refusals) unchanged.
  - `fwaste doctor` verifies install/authz verb coverage (0 unclassified verbs across all 252 registered verbs), W0 `wastedb` pins (double-build parity, digest recomputation, 40% sidecar cap), mirror root config, offline sealer URL config (strict non-empty host check), and `fwaste-runtime` `LabRuntime` balance conservation (`1_000`) + planted obligation-leak detection, exiting `8` on any planted defect.
- Added real-binary integration tests [`crates/fwaste-cli/tests/triage_doctor_bd031.rs`](crates/fwaste-cli/tests/triage_doctor_bd031.rs) and executable E2E script [`tests/e2e/gate-surf-01/bd-031.sh`](tests/e2e/gate-surf-01/bd-031.sh) with ADR-VER-04 JSON logs.

**Live `wastedb` `--density` wiring in `fwaste units convert`**
- Extended [`crates/fwaste-cli/src/units.rs`](crates/fwaste-cli/src/units.rs) (`convert_with_wastedb`) and `run.rs` so `fwaste units convert --from <q> --to <basis> --density <wastedb_claim>` executes exact rational mass ↔ volume conversions using W0 `wastedb` density priors (with `Estimation::Estimated` ceiling per `INV-MAT-2`, `in_truck_compacted` ↔ `compacted_in_truck` state alignment, `FWASTE-REF-212` `G-FALSE-FRIEND-W` refusal on `bd.al.solid_ref`, `FWASTE-REF-101` cross-state refusal, and `FWASTE-REF-103` cross-basis refusal) while preserving the existing `"no claim store"` usage error for non-`wastedb` claim IDs; tested live in [`crates/fwaste-cli/tests/wastedb_cli.rs`](crates/fwaste-cli/tests/wastedb_cli.rs).

**Verification & honesty**
- `rustfmt --edition 2024 --check` on all 10 touched Rust files: pass.
- RCH (`+1.100.0`, `-j 1`, `--locked`): `clippy -p fwaste-cli --all-targets -- -D warnings` (`ovh-a`: 0 warnings); `cargo test -p fwaste-cli` (`ts1`: 43 passed, 0 failed — `authz_cli` 1, `cli` 15, `doc_commands` 4, `grammar` 5, `quote_special` 4, `robot_docs_bd032` 1, `schema` 4, `triage_doctor_bd031` 4, `wastedb_cli` 3, unit 2); `cargo test -p xtask --test gate_scope_01 --test stack_use` (`ovh-a`: 15 + 4 passed, 0 failed).
- Not run / open: full root `--workspace` clippy/test was scoped to our packages because a sibling agent has uncommitted in-progress edits in `fwaste-verify`/`xtask` (`BD-008`); `BD-031`, `BD-032`, `BD-033`, `BD-050`, and `BD-055` remain open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### Fresh-eyes audit hardening + live CLI wiring for authz, `robot-docs` topics, and `wastedb` (BD-033, BD-032, BD-050, BD-055, BD-001..BD-006b, in progress)

Two consecutive fresh-eyes audit passes over all recently landed code in both workspaces uncovered and fixed 35 real bugs, each paired with regression tests; finished M0 engines were then wired directly into the `fwaste` CLI binary (growing `BUILT` from 11 to 21 verbs).

**Audit fixes & hardening**
- **`fwaste-core::authz` (`BD-033`).** Replaced permissive prefix fallback in `classify_verb` with an exhaustive exact-match table across all 252 registered verb IDs (unregistered verbs now fail closed with `None`); added strict 64-lowercase-hex validation for `Admin` digests; rejected negative exposure / negative mandate limits (`REF-301`), empty principals, empty `prepared_by`, and self-granted mandates (`REF-305`); restricted `World::Replay` to `Read` only per `ADR-AUTH-02`; added `AuthzRefusal::envelope_with_context` preserving `mandate` and `principal`.
- **`fwaste-core::wastedb` (`BD-050`, `BD-055`).** Fixed multi-claim query selection so materials sharing `(material_id, property)` (such as `occ_11` `bulk_density_baled`) disambiguate cleanly by basis and axes and refuse ambiguous matches (`REF-100`) or mismatched axes (`REF-204`); enforced finite values and `uncertainty_low <= value <= uncertainty_high`, malformed `axis` rejection, expanded non-SI unit bans (`scf`, `ft3/st`, etc.), strict canonical JSON sidecar parsing (`from_strict_json`), trimmed `claim_digest` hashing, and non-panicking `claims.get(...)` / positive finite dry-mass checks.
- **`fwaste-ingest` & `fwaste-mirror` (`BD-001`..`BD-006b`).** Enforced DEFLATE per-member `member_bytes_written` distance bounds, window zeroing between members, and `FHCRC` CRC-16 verification (`gzip.rs`); rejected truncated HTTP chunked WARC bodies lacking terminating `0` chunk or short reads and non-HTTP WARC response records (`warc.rs`); validated `cas_digest` hex and `retrieval_time` (`sources.rs`); validated inputs and `INV-P13` monotonicity *before* writing CAS objects (eliminating orphan CAS writes), made `expire_payload` idempotent and `prefix_digest` read `payload_expiries` from `fsqlite`, rejected path traversal / symlinks in `MANIFEST.sha256`, replayed `leases.jsonl` in recovery drills, and propagated corrupt SQLite rows instead of silently defaulting (`mirror.rs`); removed `tier_summary` gating from `evaluate_use` and preserved `t3_isolated_lane` independently of `ServiceRoute` across `ObligationSet::union` (`licence.rs`); bounds-checked `SentinelSpec` column indices, tightened control-total floor checks when authentic negatives coexist with a floor collapse, and required non-empty provenance (`sentinel.rs`); added Texas bounds & decimal-only validation in `strict_parse_tx_coord` and permutation-invariant tie-breaking in E609 GHGRP deduplication (`dialects.rs`); enforced strict unknown-flag / duplicate-flag rejection, required `--at` whenever `--lease-id` is passed to `backup`, and removed a production `assert!` (`fwaste-mirror/src/lib.rs`).
- **`fwaste-runtime` (`BD-017`).** Updated stale module doc comment to reflect CLI `Runtime::run_checked` wiring and `LabRuntime` protocol.

**Live CLI wiring (`fwaste-cli`, `BUILT`: 11 → 21 verbs)**
- **BD-033 (`GATE-AUTH-01`).** Added global flags `--world <sim|replay|shadow|reality>`, `--principal <id>`, and `--mandate <file>` to `grammar.rs` and `schema.rs`; wired `fwaste_core::authz::classify_verb` + `authorize` live into `run.rs` (enforcing `FWASTE-REF-300/301/305/306` exit 7 directly on the `fwaste` binary and stamping `world`, `principal`, and `mandate` on `FMT-ENV-1` envelopes); added [`crates/fwaste-cli/tests/authz_cli.rs`](crates/fwaste-cli/tests/authz_cli.rs) and extended [`tests/e2e/gate-auth-01/bd-033.sh`](tests/e2e/gate-auth-01/bd-033.sh).
- **BD-032.** Implemented `fwaste robot-docs tour`, `fwaste robot-docs nouns`, and `fwaste robot-docs study` in [`crates/fwaste-cli/src/docs.rs`](crates/fwaste-cli/src/docs.rs); added [`crates/fwaste-cli/tests/robot_docs_bd032.rs`](crates/fwaste-cli/tests/robot_docs_bd032.rs) (binding and running every embedded command and drill against the real `fwaste` binary) and [`tests/e2e/bd-032/run.sh`](tests/e2e/bd-032/run.sh).
- **BD-050 / BD-055 (`GATE-MAT-03`).** Wired all seven M0 `fwaste wastedb …` verbs (`pack`, `parity`, `bundle check`, `sidecar-share`, `links`, `query [--closure]`, `upstream-diff`) in [`crates/fwaste-cli/src/wastedb_cmd.rs`](crates/fwaste-cli/src/wastedb_cmd.rs) with ancestor directory discovery + `FWASTE_WASTEDB_ROOT` override, making all `wastedb` refusal next actions live-runnable in `cli.rs` and verified in [`crates/fwaste-cli/tests/wastedb_cli.rs`](crates/fwaste-cli/tests/wastedb_cli.rs).

**Verification & honesty**
- `ingest/` workspace (`+1.100.0` via RCH): `fmt --check`, `clippy --workspace --all-targets -j 1 --locked -- -D warnings` (`ovh-b`), and `cargo test --workspace` (`ts1`: 44 passed, 0 failed).
- Root workspace (`+1.100.0` via RCH): `rustfmt --edition 2024 --check` on all 27 touched Rust files; `clippy -p fwaste-core -p fwaste-runtime -p fwaste-cli --all-targets -j 1 --locked -- -D warnings` (`hz2`: 0 warnings); `cargo test -p fwaste-core -p fwaste-runtime -p fwaste-cli` (`ts1`: 0 failed, including `authz_cli`, `robot_docs_bd032`, `wastedb_cli`, `cli` 15/15, `doc_commands` 4/4, `grammar` 5/5, `quote_special` 4/4, `schema`, `gate_auth_01`, `wastedb_w0`, `lab`); `cargo test -p xtask --test gate_scope_01 --test stack_use` (`ts1`: 15/15 + 4/4 passed).
- Not run / open: full root `--workspace` clippy/test was scoped to our packages because a sibling agent had in-progress edits in `fwaste-verify`/`xtask` (`BD-008`); all touched beads stay open pending independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### The bead-closure audit: `fwaste-verify beads audit` (BD-022, GATE-VERIFY-02, in progress)

ADR-VER-05 says a bead closes only with evidence: a `GateRecord` from the independent runner, or, for the bootstrap
beads, a hash-addressed bundle that a `GateRecord` rerun later replaces. Nothing checked that. A bead could be closed
with any reason at all, and PM-8 (a self-verified PASS closing a milestone) had no guard. Every bead's closure
depends on this audit (it is a closing prerequisite outside the graph for all of them), and GATE-VERIFY-02 is an M0
exit gate.

**Delivered capability** ([`beads.rs`](crates/fwaste-verify/src/beads.rs),
[`beads_audit.rs`](crates/fwaste-verify/tests/beads_audit.rs))
- **`fwaste-verify beads audit <issues.jsonl> [--root <dir>] [--records <dir> --trust <file>]`** reads the tracker's
  export and judges every closed bead by what its close reason cites:
  - `gate_record:sha256:<hex>`: the record is found under `--records`. It is checked by the BD-021 verifier against
    the operator's trust file, and counts only when it verifies, its result is `pass`, and it is for a gate or KA row
    the bead's "Done when" line names. A `pass_self_verified` record verifies and never counts (PM-8). A record
    signed by a key the trust file does not authorize does not verify.
  - `evidence/bootstrap/BD-xxx/`: accepted only for a bead whose own text grants the bootstrap route, only for its
    own bundle, and only when every manifest line matches a regular file inside the bundle and the manifest lists
    `command.txt` and `source_revision.txt`. These closures are listed as awaiting their `GateRecord`.
  - A closed epic stands when all its children are closed.

  Exit 0 when every closure stands. Otherwise exit 8 with FWASTE-REF-537, naming each closure that does not and why.
  The audit changes nothing; reopening is `br reopen <id>`.
- **FWASTE-REF-537** joins `fwaste-core`'s typed codes, with its registered next action.
- **On this repository:** the six closed beads are BD-000, BD-010, BD-011, BD-012, BD-015 and BD-021. Each cites its
  own bundle, is granted the bootstrap route, and its bundle verifies with `shasum -a 256 -c` (checked locally). A
  test audits the real export, but it is `#[ignore]`d: rch never syncs `.beads/` to build workers (it is in rch's own
  transfer excludes, which this repository does not change), so that test has not run. Run it where the checkout
  has the export: `cargo test -p fwaste-verify --test beads_audit -- --ignored`.
- **Tests**, a planted tracker with real bundles and records signed by real Ed25519 keys. Each of 16 closures stands
  or fails for its own reason:
  - **stand:** a bootstrap bundle, a gate record, a KA-run record, an epic with closed children;
  - **self-verified:** a `pass_self_verified` record is reported as such and not counted;
  - **fail:** no citation; the bootstrap route not granted; another bead's bundle; a tampered bundle file; a
    manifest missing `source_revision.txt`; a manifest line escaping the bundle; an author-signed record; a record
    for another gate; a record not found; a failed result; an epic with an open child.

  The binary refuses the planted tracker with REF-537 (exit 8), passes its clean subset (exit 0), and treats four
  malformed calls as usage errors.
- **Gate run** on rch workers: the planted-tracker and binary tests pass; `cargo test --workspace` passed 331, 0
  failed, 1 ignored (the repository audit above); workspace clippy is clean. Two compile errors in the new test
  were fixed before any test ran: a refusal code compared with a number (caught by the remote build), and an array
  where a slice was expected (found on rereading).
- **Mutation check.** Nine single mutations of the audit, sources restored byte-identical. A test failed for every
  one:
  - bundle files never hashed;
  - the bootstrap route granted to every bead;
  - another bead's bundle accepted;
  - a self-verified pass counted;
  - a record for any gate accepted;
  - an epic with open children standing;
  - the audit passing whatever it found;
  - manifest paths allowed outside the bundle;
  - the required bundle files not required.

**Does not claim.** A bootstrap bundle's log is its author's; the audit checks the bundle's integrity, not that the
tests ran as logged (the `GateRecord` rerun is that check). It does not check that a bundle holds no file beyond its
manifest, nor that a record's checkout is the commit the bead's work landed in. No bead has a `GateRecord` yet: that
needs the independent runner account and trust file, an owner decision.

### Every verb's schema, example and `--json`: `fwaste robot-docs schema` (BD-030 closed, GATE-SURF-01 schema arm)

GATE-SURF-01 is an M0 exit gate. Its schema arm asks that every verb in `registries/verbs.toml` have a schema, an
example and `--json`. ADR-SURF-01 says the schemas are generated from that registry, and §44.4 pins the envelope's
`no_claim` members with `const: false` "in the schema". Until now there was no schema for anything: an agent learnt
a verb's inputs from its synopsis string, and nothing checked that every verb's output was one well-formed
envelope.

**Delivered capability** ([`schema.rs`](crates/fwaste-wire/src/schema.rs),
[`schema.rs`](crates/fwaste-cli/src/schema.rs), [`schema.rs`](crates/fwaste-cli/tests/schema.rs))
- **The envelope schema.** `fwaste_wire::schema::envelope_schema()` is the JSON Schema (draft 2020-12) of
  `FMT-ENV-1`. It is built from the constants the envelope's own check uses: the exit codes, worlds, result kinds,
  next-action programs and the eight no-claim names, each pinned `const: false`. Refusals and next actions are
  `$defs`; a `cmd` action must start with `fwaste`, `fwaste-verify` or `fwaste-gaterun`, and a `human` one has no
  argv. The rules that tie fields together stay in `Envelope::check`, which every envelope passes on the way out.
- **A validator that fails closed.** `fwaste_wire::schema::validate` asserts `type`, `const`, `enum`, `properties`,
  `required`, `additionalProperties`, `prefixItems`, `items`, `minItems`, `maxItems`, `minLength`, `maxLength`,
  `oneOf` and local `$ref`. Any other keyword is reported as a violation, so a schema cannot claim a rule the
  validator skips.
- **Every verb's input schema and example**, generated from the verb table:
  - one member per positional arg, flag and global flag, named without dashes (`--as-of` is `as_of`), with
    `x-fwaste-position` or `x-fwaste-flag` saying where it goes on the command line;
  - `--owner <merchant|integrated|public>` becomes an `enum`, a flag without a value a boolean, any other a string;
  - the args and required flags are required, and nothing else is allowed;
  - the example is the shortest call, with its `<placeholders>` listed.
- **`fwaste robot-docs schema [--verb <id>] [--milestone <m>]`** prints the envelope schema and each verb's entry
  (synopsis, milestone, section, built flag, input schema, example). The default is the verbs registered by this
  build's milestone. A misspelt `--verb` gets a runnable "did you mean"; `robot-docs` now points at the command.
- **Tests** (`cargo test -p fwaste-cli --test schema`, `-p fwaste-wire`):
  - for all 252 verbs, the example resolves to its verb and binds; the bound call, as an object, fits the verb's
    input schema with and without `--json`; members never collide;
  - planted inputs are refused: a missing required flag or arg, a misspelt member, a string for a boolean, a value
    outside a flag's set, a dashed member name;
  - **`--json` on every verb:** each of the 252 examples runs through the real binary with `--json` in an empty
    scratch directory. Each prints exactly one line, a checked `FMT-ENV-1` envelope that names its verb, matches the
    process exit and fits the envelope schema. Verbs registered for a later milestone must be FWASTE-REF-535, and
    unbuilt M0 verbs a usage error. The directory must still be empty afterwards;
  - 23 planted envelope defects, each reported (a `no_claim` member true or null, a ninth member, result kind
    `card`, exit 1, an unknown key, a `cmd` action running `rm`, a `human` action with an argv, a refusal with exit 0,
    and more), and the validator's fail-closed cases.
- **Parse arm extended to e2e scripts.** GATE-SURF-01 names "docs, refusals and e2e scripts"; `doc_commands` now
  also scans every script under `tests/e2e/`.
- **Gate run** on rch workers: the new tests pass (4 in `fwaste-cli`'s schema test, 4 schema unit tests in
  `fwaste-wire`, the extended parse test and its scanner test, the 15 CLI tests with the index's fourth pointer).
  `cargo test --workspace` passed 331, 0 failed, 1 ignored (BD-022's, below). Workspace clippy with `-D warnings`
  is clean, and `cargo fmt --all --check` passes. Two slips were fixed on the way: the remote build rejected a new
  unit test (a temporary borrowed past its statement) before any test ran, and the first clippy run flagged an
  explicit dereference in the schema test.
- **Mutation check.** Ten single mutations, one per run, sources restored byte-identical. A test failed for every
  one:
  - `no_claim` members no longer pinned `false`;
  - `oneOf` accepting two branches;
  - an unknown keyword skipped;
  - `additionalProperties: false` not enforced;
  - global flags left out of verb schemas;
  - required flags not required;
  - the example missing its required flags;
  - the default ignoring the milestone;
  - the did-you-mean pointing elsewhere;
  - member names keeping their dashes.

**BD-030 closed** on its bootstrap bundle, [`evidence/bootstrap/BD-030/`](evidence/bootstrap/BD-030/) at 92b23b5.
The whole `fwaste-cli` suite passed on rch worker vmi1227854 with the tested paths clean, logging 332 ADR-VER-04
steps. The manifest verifies, and its planted tampered-log and missing-file copies are rejected. Both of the bead's
closing arms have tests: schema (above) and parse (every `fwaste …` command in the plan, docs, refusal next actions
and e2e scripts parses). The run is self-run and not independently verified: `fwaste-gaterun` reruns it for a
`GateRecord` once the independent runner exists, and BD-022's audit reopens the bead if that rerun fails.

**Does not claim.** The schemas describe inputs and the shared envelope, not each verb's result. A verb's result
schema needs the verb built, and 48 of the 59 M0 verbs are not. The example is a call's shape with placeholders,
not a run on real inputs. Two GATE-SURF-01 arms remain: a refusal known-answer per verb and triage within 1 s, both
BD-031's.

### Isolated ingest closure, `fwaste-mirror`, `DatasetRights`, sentinels, dialects and restore drill (BD-001..BD-006b, in progress)

The `ingest/` workspace isolates `fsqlite = "=0.5.1"` (carrying `asupersync 0.6.2`) from the main closure
(`asupersync = "=0.7.0"`), per ADR-SUB-02 and `registries/scope.toml`. Agents never fetch; operators drive
`fwaste-mirror` to import WARCs into CAS + `fsqlite`, enforce licence rights, detect drift, and verify backups.

**Delivered capability** ([`ingest/Cargo.toml`](ingest/Cargo.toml),
[`fwaste-ingest`](ingest/crates/fwaste-ingest/src/lib.rs),
[`fwaste-mirror`](ingest/crates/fwaste-mirror/src/lib.rs))
- **Mirror store (`BD-001`, `BD-002`).** Content-addressed payload store (`fwaste-ledger::Cas`) backed by a
  bitemporal `fsqlite` index (`mirror.db`), multi-member `.warc.gz` decoder (zero-dep RFC 1952/1951 inflate +
  WARC/1.0-1.1 parser), byte-identical payload re-read with CAS tamper detection (`FWASTE-REF-530`), `as-known-at`
  snapshot cuts (`INV-P13`, `INV-TWIN-6`), staleness clock (`FWASTE-REF-231`), missing-snapshot refusal
  (`FWASTE-REF-253`), and repeat-vintage immutability that blocks backdating (`FWASTE-REF-208`).
- **Release- and theme-level `DatasetRights` (`BD-003`, `GATE-TWIN-09` M0 arm).** Per-release/theme rights records
  separating Overture Places vs Transportation and Microsoft CDLA-2.0 vs archived ODbL, enforcing `FWASTE-REF-250`
  (disallowed use / unresolved holding state / ODbL obligation drop / private rates / `OPEN-TWIN-4`) and
  `FWASTE-REF-252` (T3 `eip.ghgrp_ry2024` isolated from T1 core lanes), plus store-wide `lint_store`.
- **Sentinels, quarantine and semantic drift (`BD-004`, `BD-006b`, `GATE-DATA-04`).** Typed `FetchStatus`
  (`Admitted`, `FetchFailed`, `NotFound`, `SchemaDrift`, `SemanticDrift`, `Unchanged`, `Expired`), HTTP 500
  transport failure never read as absence (`INV-TWIN-8`, `FWASTE-REF-256`), quarantine tasks (`FWASTE-REF-254`,
  `FWASTE-REF-257`), and all 6 planted semantic drift fixtures (`GATE-DATA-04`).
- **All 9 ADR-DATA-03 dialect rules (`BD-005`, `GATE-DATA-03`).** SWIS UTF-16LE + shifted header, NPRI cp1252, BC
  AMS positive longitude + Excel serial date, GA 90/0 placeholders + duplicate capacity rows, TX 2-dp coords, NY
  mixed WGS84/UTM18N CRS, closure years 3660/4158/4820, IN 60,000-row truncation check, and GHGRP duplicate method
  rows (E609) — each verified with fixtures that fail without the rule and pass with it.
- **Backup, restore drill and payload expiry (`BD-006`, `GATE-DATA-05`).** Backup and restore drill replaying to
  an identical committed-prefix digest (tampered backup refused with `FWASTE-REF-530`), authorized payload expiry
  and half-open retention lease expiry (`now >= expires_at` -> `FWASTE-REF-511`, never a cache hit), circular
  validation refusal (`FWASTE-REF-251`), and `fwaste-mirror check-capture-report` verified against the anchored
  [`evidence/bootstrap/BD-000/report.md`](evidence/bootstrap/BD-000/report.md).
- **E2E scripts.** Executable scripts in `tests/e2e/{bd-001,bd-002,bd-004,gate-twin-09-m0-arm,gate-data-03,gate-data-04,gate-data-05}/`
  emitting `gaterun::check_steps`-compatible ADR-VER-04 JSON lines from the compiled `fwaste-mirror` binary.
- **Verification.**
  - `cargo fmt --manifest-path ingest/Cargo.toml -p fwaste-ingest -p fwaste-mirror -- --check`: pass.
  - `cargo +1.100.0 clippy --manifest-path ingest/Cargo.toml --workspace --all-targets -j 1 --locked -- -D warnings`
    (remote `vmi1167313`): pass (198 crates, 0 warnings).
  - `cargo test --manifest-path ingest/Cargo.toml --workspace -j 1 --locked --config 'profile.dev.debug=false' --config 'profile.test.debug=false'`
    (remote `ts1`): pass, 39/39 tests (2 unit + 5 `bd_001_mirror` + 4 `bd_004_sentinels` + 12 `gate_data_03_dialects`
    + 5 `gate_data_05_restore` + 8 `gate_twin_09_m0` + 3 `fwaste-mirror` binary CLI tests). Two real bugs caught and
    fixed during testing: `ExportLease::check_valid_at` `>` vs `>=` boundary and `check-capture-report` matching
    `Not captured:`/`withheld` in `evidence/bootstrap/BD-000/report.md`.
  - `xtask::gate_scope_01` and `xtask::stack_use` (remote `ts1`): pass, validating the `ingest/` closure allowlist
    and single `asupersync 0.6.2` package id.
  - `cd evidence/bootstrap/BD-000 && shasum -a 256 -c MANIFEST.sha256`: pass (32/32 OK).
- **Not in this slice; BD-001..BD-006b stay open:**
  - Live import of the 3.9 GB local `data/week1/` WARCs (git-ignored and rch-ignored on this host);
  - Live bash E2E script execution under `fwaste-gaterun e2e` and independent `GateRecord` + `BD-022` audit closure.

### `wastedb` W0 packs, sidecar, `WasteMaterialBundle` and `GATE-MAT-03` oracle (BD-050, BD-055, in progress)

W0 waste-domain material data authored as upstream-shaped matdb TSV packs under
[`wastedb/packs/waste-v1/`](wastedb/packs/waste-v1/) paired with
[`wastedb/sidecar/wastedb-ext.json`](wastedb/sidecar/wastedb-ext.json) and compiled/validated by
[`crates/fwaste-core/src/wastedb.rs`](crates/fwaste-core/src/wastedb.rs).

**Delivered capability**
- Five SI-only TSV packs (`msw_composition_2018.tsv`, `bulk_density_by_state.tsv`, `paper_occ_grades.tsv`,
  `ferrous_grades.tsv`, `market_index_links.tsv`) with zero prices (`INV-MAT-1`), `T-OPEN` tier (honoring
  `OPEN-MAT-1`), exact `as_generated` simplex closure to `1.000` with explicit `other = 0.029` and
  `allow_renormalization = false` (P09), aluminum solid false-friend guard row (`2700 kg/m³`), and opaque BLS PPI
  links.
- Deterministic double-build parity (`compile_bundle_twice`, `FWASTE-REF-205`), all 6/6 negative refusals
  (`REF-103`, `REF-200`, `REF-203`, `REF-100`, `REF-205`, `REF-212`), `INV-MAT-2` (`REF-201`), unstated
  uncertainty (`REF-202`), sidecar share check (~26.8% `<= 40%`), inseparable `WasteMaterialBundle` digest binding
  and indispensable sidecar fields (`REF-513`, A22), composition closure (`REF-105`), exact `Ratio` MRF
  paper-removal conservation oracle (`GATE-MAT-03`), Buswell cellulose oracle (`0.4147 L CH4/g`), and LFG unit
  oracle (`100 m³/Mg = 3,203.69 ft³/st`).
- Tests in [`crates/fwaste-core/tests/wastedb_w0.rs`](crates/fwaste-core/tests/wastedb_w0.rs) (4/4 pass on `ts1`,
  including `prop_mrf_paper_removal_conserves_mass_and_simplex_closure`) and E2E scripts
  [`tests/e2e/bd-050/run.sh`](tests/e2e/bd-050/run.sh) and
  [`tests/e2e/gate-mat-03/bd-055.sh`](tests/e2e/gate-mat-03/bd-055.sh).
- **Not in this slice; BD-050 and BD-055 stay open:**
  - `xtask matdb-pack` parity against pinned FrankenSim on the verification runner (BD-051);
  - `fwaste wastedb` CLI verbs and independent `fwaste-gaterun` closure.

### Runtime CLI wiring, `LabRuntime` determinism, and authorization matrix (BD-017, BD-033, in progress)

Closed the top M0 wiring gap from the reality check (`fwaste-cli` had not linked `fwaste-runtime`, leaving
`xtask check-stack-use`'s `cx-call-site-reached` at `Fail`), added real `asupersync::lab::LabRuntime` determinism
checks, and implemented the `GATE-AUTH-01` authorization matrix across all 224 registered verbs.

**Delivered capability**
- **BD-017 (`fwaste-runtime` + `fwaste-cli`).** Added `Runtime::run_checked` in
  [`crates/fwaste-runtime/src/lib.rs`](crates/fwaste-runtime/src/lib.rs) (checks ambient `asupersync::cx::Cx`
  checkpoint without exposing `Cx` to kernels, ADR-SUB-04), wired [`crates/fwaste-cli/src/main.rs`](crates/fwaste-cli/src/main.rs)
  through it, tightened [`crates/xtask/tests/stack_use.rs`](crates/xtask/tests/stack_use.rs) to assert
  `cx-call-site-reached == Status::Pass`, and added real `asupersync::lab::LabRuntime` bitwise-determinism and
  planted-obligation-leak oracle tests in [`crates/fwaste-runtime/src/lab.rs`](crates/fwaste-runtime/src/lab.rs)
  and [`crates/fwaste-runtime/tests/lab.rs`](crates/fwaste-runtime/tests/lab.rs) (3/3 pass on `ts1`). E2E scripts
  in `tests/e2e/gate-sub-admit-01/bd-017.sh` and `tests/e2e/gate-sub-stable-01/bd-017.sh`.
- **BD-033 (`GATE-AUTH-01`).** Added [`crates/fwaste-core/src/authz.rs`](crates/fwaste-core/src/authz.rs)
  implementing `ActionClass`, `DeskKind`, `ExposureLimit`, `Mandate`, `AuthorityBasis`, `authorize`, and
  `classify_verb` covering all 224 verbs in `registries/verbs.toml`, enforcing all five exit-7 refusals
  (`FWASTE-REF-300`, `301`, `304`, `305`, `306`). Verified in
  [`crates/fwaste-core/tests/gate_auth_01.rs`](crates/fwaste-core/tests/gate_auth_01.rs) (3/3 pass on `ts1`,
  including 64-case `INV-P3` proptest) with E2E script
  [`tests/e2e/gate-auth-01/bd-033.sh`](tests/e2e/gate-auth-01/bd-033.sh).
- **Verification.** `cargo test -j 1 --locked --config 'profile.dev.debug=false' --config 'profile.test.debug=false' -p fwaste-core -p fwaste-runtime -p fwaste-cli -p xtask`
  on `ts1`: 198/198 passed (exit 0); `cargo clippy --workspace --all-targets -j 1 -- -D warnings` on `ts1` prior to
  concurrent WIP edits in `fwaste-wire`: pass (125 crates, 0 warnings); `cargo fmt -p fwaste-core -p fwaste-runtime -p fwaste-cli -p xtask -- --check`: pass.
- **Not in this slice; BD-017 and BD-033 stay open:**
  - Enforcing `fwaste_core::authz::authorize` inside live `fwaste` CLI verb dispatch for effectful verbs (M1/M2);
  - Live `tests/e2e/{bd-050,gate-mat-03,gate-auth-01}` bash runs hit transient `RCH-E330` fleet disk contention;
  - Independent `fwaste-gaterun` `GateRecord` runs and `BD-022` audit closure (ADR-VER-05).

### Plan amendment: the CLI no longer waits for the refusal gates (BD-030 / BD-014)

The bead graph had the generated CLI (BD-030) blocked until the refusal registry (BD-014) closed. Three of
BD-014's closing arms need that CLI:
- GATE-CORE-02's "every `cmd` action runs in a test";
- GATE-CORE-02's "every registered verb has ≥ 1 refusal KA";
- GATE-CORE-03's golden `false` literals through the CLI.

Neither bead could ever close, and M0 with them. The CLI needs only the registry file and `fwaste-core`'s code
table, both already built.

**Fixes**
- Plan §57.2: BD-030 now depends on BD-011 and BD-012, both closed, so it is ready. A new note records that BD-030
  is a closing prerequisite of BD-014 outside the blocking graph. The reverse edge was tried and `br` refused it:
  it forms a cycle through the WP-01 epic, because BD-030 depends on two of that epic's beads.
- Generator: the "before the verb registry" note in eight bootstrap beads said no `fwaste` verb exists until
  BD-014 closes. The verb registry is BD-030's, so the note now names BD-030.
- GATE-CORE-02's 25% cap on `human` next actions is unchanged and still fails. It stays an owner decision.

### The first decision card: `fwaste quote special`, E124 in closed form (BD-084a, in progress)

GATE-DECIDE-01's M0 arm asks for the E124 special-waste card in closed form: KA-60..62's rev 2 set, λ marked
uncertified, and the profile as an input file. Journey J2 (§4.3) is the use: a merchant landfill prices a special-waste
offer, and the answer is a robust-accept price band with the conditions under which the decision flips. Before this,
the thin trace (BD-027) showed the card's shape undiscounted, inside a test.

**Delivered capability** ([`special.rs`](crates/fwaste-cli/src/special.rs),
[`quote_special.rs`](crates/fwaste-cli/tests/quote_special.rs))
- **The verb.** `fwaste quote special --profile <file>` reads a JSON profile (`fwaste.special_waste_profile.v1`). The
  profile states:
  - tons a year, years, price and variable cost per short ton;
  - the AUF interval;
  - the displaced stream's contribution per cy and its basis;
  - the discount rate and the remaining-life set.

  The verb returns one `FMT-ENV-1` envelope. It is now registered for M0, with `--profile` required.
- **The card.** On one basis, contribution per cy (ADR-AIR-08):
  - the offer is worth `(price − variable cost) × tons a year × a(years, r)`;
  - the displaced airspace is worth `airspace × contribution per cy`, realised at the remaining life T;
  - the net rises with T and with the AUF, so its range over the sets is reached at their corners.

  The verdict is `robust_accept`, `robust_reject` or `indeterminate` (ADR-DECIDE-01). An indeterminate card never
  names one action. It reports:
  - the flip T* at each AUF end, and whether it lies inside the life set (decided exactly);
  - the robust-accept price, the lowest price at which accepting is positive at every corner;
  - the price at or below which accepting never pays;
  - two next actions: narrow the life set (the cheapest separating evidence), or counter at the robust-accept price.
- **E124 as J2 states it.** 100,000 st a year for 5 years at $45/st with a $5/st variable cost, 0.40 st/cy, $32/cy,
  r = 7%, life [8, 20] yr gives:
  - an `indeterminate` verdict, with T* = 13.18 yr inside the set;
  - a robust-accept price of $61.78/st;
  - a net PV of −$6,879,574 at T = 8 and +$6,064,030 at T = 20.
- **λ is marked uncertified.** The $32/cy is the displaced stream's contribution (E123). The closed form treats
  displacement as linear and values it as a finite change at T. That is an assumption, not a dual certificate, so the
  card says `certified: false`. The λ-certified card is BD-084's, at M1.
- **Exact arithmetic.** Discount factors to 200 years exceed i128 rationals. Every amount is therefore an interval of
  exact rationals, rounded outward to 10⁻¹⁸ at each step, and money is printed as its interval to the cent. T* needs a
  logarithm, so it is a display value computed in floating point.
- **Refusals, each with its registered next action** (now in `fwaste-core`'s `RefCode`):
  - FWASTE-REF-808: a profile with no determination (unprofiled special waste). The card is not an acceptance
    determination.
  - FWASTE-REF-122: the displaced side stated on gross revenue. This is KA-60 rev 1's error, mixing bases.
  - FWASTE-REF-174: the internalization rate as the objective.
  - FWASTE-REF-185: any other local KPI as the objective.
- **Known answers.** KA-WST-60 (rev 2), 61 (rev 2), 61b, 61c and 62 (rev 2) now carry fixtures in the KA register.
  They run through the card (`cargo test -p xtask --test ka_register`). Results:
  - −$20,000,000 undiscounted;
  - a 4.1002 annuity, $16,400,790 and T* 13.18 yr;
  - nets at T = 8, 13, 20 and 40;
  - T* 20.63 and 10.18 yr at 4% and 10%;
  - $61.78, $69.89 and $55.47/st at 0.40, 0.35 and 0.45 st/cy.

  Each is compared at the places the row states, with both ends of its interval required to agree.
- **e2e.** [`bd-084a.sh`](tests/e2e/gate-decide-01-m0-arm/bd-084a.sh) runs the verb's tests under a run id and counts
  their ADR-VER-04 steps.
- **Decisions made for the owner.**
  - `quote.special` moved from M1 to M0 in `registries/verbs.toml`: its milestone had been bootstrapped mechanically,
    and this M0 gate drives it.
  - REF-122, 174 and 808 are raised at the card's boundary, although other beads own them.
- **Does not claim.**
  - The λ-certified arm, `--site` (the twin's AUF set and λ) and the annual-cap regime are BD-084's, at M1. `--site`
    is refused at M0 with that explanation.
  - The card values one offer, not the joint continuation value (ADR-AIR-06).
  - No independent re-implementation. The KA rows' published figures are the external check.
- **Gate run.** On rch workers: the verb's 4 tests (21 ADR-VER-04 steps) and the 13 register tests, including the
  five E124 rows, pass. Workspace clippy with `-D warnings` is clean. `cargo test --workspace` passed 310, 0 failed (a first run stalled in a worker's dependency build and was rerun). Three failures on the way were fixed:
  - the result kind `card` is not one the envelope allows, so the card now says `robust` (with its action) or
    `indeterminate`;
  - two rounded factors multiplied overflowed i128;
  - rounding a quotient by scaling its numerator overflowed. The card now rounds by long division, and compares with
    `Ratio`'s overflow-free ordering. An earlier min/max silently kept its first value when a comparison overflowed.
- **Mutation check.** Nine mutations of the card, one per run, with the source restored byte-identical. A test
  failed for every one:
  - the worst corner taken at the high AUF;
  - discounting by (1 + r) rather than its reciprocal;
  - the robust-accept price rounded down;
  - a gross displaced basis accepted;
  - the annuity starting at year 0;
  - every flip reported inside the life set;
  - robust acceptance decided at the best corner;
  - any objective accepted;
  - an unprofiled waste priced.

### The known-answer register: every Appendix K row and revision, locked (BD-024, in progress)

Known answers are how this project checks its arithmetic: a module is done when its KA rows run green under
`fwaste-gaterun ka run` (K.5). ADR-VER-06 makes them immutable: a correction is a new revision citing its ruling, and
the old one stays as a negative fixture. Until now the rows existed only as prose in Appendix K, so nothing stopped a
failing fixture from being "fixed" by editing its expected value. The first decision card (BD-084a, KA-60..62) and
the M1 matrix run (BD-114) both read this register.

**Delivered capability** ([`ka.rs`](crates/xtask/src/ka.rs), [`ka.toml`](registries/ka.toml),
[`ka.lock`](registries/ka.lock))
- **Every row and revision.** `registries/ka.toml` holds all 94 KA rows of Appendix K (KA-WST-01..77 and 80..92, with
  61b/c and 64b/c) and their 121 revisions:
  - revision 1 is the row's bullet, word for word;
  - each correction in K.2 adds a revision to every row its heading names, one ruling per paragraph. For example,
    KA-04 has rev 2 (the units restatement, then ADR-AIR-08's contribution basis) and rev 3 (P08's mass basis);
  - KA-25 and KA-58 carry their scope notes.
  - `module` and `milestone` come from the K.5 matrix; KA-14, 15 and 50 have no assignment there.

  A test holds the register equal to the assembled plan's Appendix K, row by row and paragraph by paragraph.
- **Immutability.** `registries/ka.lock` holds one digest per revision text, fixture and set of notes, and is
  append-only.
  - Editing or removing a locked part is FWASTE-REF-538 (exit 8), and the evidence names each part.
  - A part with no lock line is FWASTE-REF-541, whose evidence is the lines to append.
  - Rules also refused as REF-541: a correction without its rulings, revisions out of order, a duplicate or malformed
    id, an inexact (non-string) value, a fixture without its runner, an unknown milestone.
- **The active revision.** `Register::fixture(id, revision)` resolves to the active revision only. A test written
  against a superseded revision is refused even when its amounts would still match. That is ADR-VER-06's "exactly one
  active revision" (§60.3) and the bead's separate revision assertion.
- **Executable fixtures.** KA-WST-01 (rev 2), 02, 03 and 66 now run from their fixtures against `fwaste-core`'s
  exact units. Expected values are decimal strings, compared at the places they are written with. These four are
  the smoke rows whose module (K.5: `fwaste-core::units`) exists.
- **Plan.** Appendix H.4 now shows the register's real form (`registries/ka.toml`, string values, the lock), and the
  beads were regenerated.
- **Tests:** 8 in [`ka_register.rs`](crates/xtask/tests/ka_register.rs), each with an ADR-VER-04 step line:
  - the Appendix K match;
  - 6 edits in place and removals (REF-538);
  - a correction, through its lock lines, with the superseded fixture refused;
  - 13 malformed registers and 4 unresolvable references (REF-541);
  - the four rows.
- **Does not claim.**
  - KA-60..65 (the E124 card and the twin compiler) and KA-76 and 92 (the frozen bench bytes, which stay in local
    data) do not run yet, so the bead's "done when" is not met.
  - The lock lives in the same repository: rewriting a revision and its lock line together is caught by review and
    by signed records that bind both files as inputs, not by this check.
  - `fwaste-verify plan check` (REF-541's next action) is BD-008's and is not built.
  - The register is checked in `xtask` because `toml` is allowlisted only there (`registries/scope.toml`).
- **Gate run.** All 8 register tests pass on an rch worker. The first remote compile failed on a type error in
  the lock check (fixed). Workspace clippy with `-D warnings` failed once on `type_complexity` (fixed with a type
  alias) and is now clean. `cargo test --workspace` passed 301, 0 failed, before the alias; the register tests and
  clippy were rerun after it.
- **Mutation check.** Eight mutations, one per run, with the source restored byte-identical. A test failed for every
  one:
  - a changed digest accepted;
  - a removed part accepted (the first form of this mutation did not compile, and was rerun in a form that did);
  - a stale revision selected;
  - a correction accepted without its rulings;
  - stray whitespace accepted;
  - fixtures left unlocked;
  - a heading's row range read as its first row;
  - a runner naming another row.

### The gate runner, slice 2: `ka run`, `e2e`, `monitor`, and records that bind their inputs (BD-028, in progress)

Slice 1 ran gates only. ADR-VER-02 also gives the runner known-answer rows, end-to-end scripts and kill-criterion
monitors, each bound to the exact inputs it read. The first decision card is on that path: BD-024's KA register
runs through `ka run`, and BD-084a's E124 card waits on BD-024.

**Delivered capability** ([`gaterun.rs`](crates/xtask/src/gaterun.rs))
- **One registration per kind.** A command id is `gate:<gate id>`, `ka:<KA id>`, `e2e:<name>` or
  `monitor:<name>`, and each kind runs only through its own verb.
  - A KA row's rung must be `KA`, and a monitor's class must be `monitor`.
  - Every kind names the gate it serves, so `fwaste-verify record --gate <id>` checks its record unchanged.
- **Inputs bound from the checkout.** A registration may list paths inside the checkout. The runner hashes them
  from the clean checkout, never the working tree, into the record's `inputs`. It also writes one
  `input <path> <digest>` line per input at the head of the signed log. An input that is missing, not a regular
  file, or reached through a symbolic link stops the run before anything is written.
- **`e2e <name>`** gives the script a fresh run id in `FWASTE_E2E_RUN_ID`. The run passes only if the script exits 0
  and logs at least one ADR-VER-04 step under that run id, with every step line well formed: step, command, exit
  code, `sha256:` envelope digest, duration, refusal codes and next actions. A step under another run id (a stale or
  borrowed log) fails the run.
- **`ka run --matrix <milestone>`** runs every KA row registered for the milestone, in id order and at one commit,
  with one signed record each (GATE-SCOPE-03's form).
- **Toolchain.** The record's toolchain is the one the checkout selects: `rustc -vV`'s version and host, and
  `cargo --version`.
- **Slice 1's own logs.** The runner tests' ADR-VER-04 lines had no `envelope_digest`, which the new `e2e` check
  would rightly refuse. Each now digests what its step produced: the signed record, or the refusal.
- **Tests:** 5 new, 16 in all, on real git repositories, homes and child processes:
  - a KA row whose committed bytes, not an uncommitted edit, reach the record, which `fwaste-verify` accepts only
    when the trust file registers the row;
  - missing, linked and directory inputs refused before anything runs;
  - five `e2e` scripts: well-formed, silent, stale run id, malformed step, failing exit;
  - the matrix running only its milestone, and each verb refusing another kind's registration;
  - 15 malformed registrations.
- **Does not claim.**
  - Registration in dsr. That is the owner's release registry, outside this repository.
  - What the rows, scripts and monitors check. Those are BD-024's, BD-023's and the monitor beads'.
  - Independence, as in slice 1.
- **Gate run.** All 16 runner tests pass on an rch worker. The first run failed 2 of them: two new verbs were
  named `gaterun.ka_run` and `gaterun.ka_matrix`, which the envelope's dotted-lowercase rule refuses. They are now
  `gaterun.ka.run` and `gaterun.ka.matrix`. Workspace clippy with `-D warnings` is clean, and
  `cargo test --workspace` passed 293, 0 failed.
- **Mutation check.** Seven mutations, one per run, with the source restored byte-identical. A test failed for every
  one:
  - inputs hashed from the working tree rather than the checkout;
  - a symbolic link accepted as an input;
  - a step under another run id accepted;
  - the matrix ignoring the milestone;
  - a KA row registered off the KA rung;
  - the script never given its run id;
  - a record binding no inputs.

### The M0 thin trace: ticket → airspace debit → λ → E124 card → verified receipt (BD-027, in progress)

GATE-SCOPE-02 blocks M0 until one ticket-to-verifier trace runs through the seams S2 → S3 → S7 → E124 card → receipt
→ `fwaste-verify`. Each piece existed on its own: exact units and density claims in `fwaste-core`, the journal and
receipts in `fwaste-ledger`, and the offline checker. Nothing connected them. This fixture does, through the real
crates; the M1 stream, disposal and `lambda` modules replace it.

**Delivered capability** ([`thin_trace.rs`](crates/fwaste-verify/tests/thin_trace.rs),
[`run.sh`](tests/e2e/bd-027/run.sh))
- **S2, the ticket.** Gross 36.000 st and tare 16.000 st, both on a certified-static scale. `fwaste-core` classifies
  the truck's move as conserved, and its residual is exactly −20 st in µg. Recorded as a `CustodyMove`.
- **S3, the airspace debit.** The net mass at the measured AUF *interval* [0.38, 0.42] st/cy (a density claim is
  never zero-uncertainty) occupies [47.61, 52.64] cy, rounded outward. Recorded as an `AirspaceDebit` whose parent
  is the ticket.
  - `fwaste-core`'s own density arithmetic confirms the debit brackets the ticket's mass.
  - INV-LEDGER-1 holds: the debit covers the placement, and the ticket alone is refused (REF-111).
- **S7, λ.** λ is $0–$32/cy, regime-tagged (slack to lifetime), and marked uncertified: M0 has no LP and so no dual
  certificate.
- **The E124 card** for 500,000 st at $45/st, recorded as an `Admission` whose parent is the debit:
  - airspace is [1,190,476.19, 1,315,789.48] cy, and revenue $22.5M, or [$17.10, $18.90]/cy;
  - against λ that gives a margin of [−$14.90, $18.90]/cy, so the result is `indeterminate`, with break-even λ at
    $17.10–$18.90/cy;
  - accepting is robust only at $84.22/st or more;
  - at the measured point it reproduces E124's own figures, 1.25 M cy and $18/cy.
- **What the card will not say.** E124's "$40M opportunity cost at $32/cy" is λ × ΔK used as a finite-change value.
  The card refuses it with FWASTE-REF-124 (review E04), and the next action re-solves the finite change for the
  offer's airspace. Two more refusals:
  - a point answer inside the flip is REF-400;
  - λ per ton without a measured density is REF-170.

  The three codes are now in `fwaste-core`'s `RefCode`, with their registered next actions. They are owned by the
  M1 airspace beads (BD-083, BD-083b).
- **Receipts and replay.**
  - The three receipts verify in the ledger, and the exported bundle verifies offline with `fwaste-verify`.
  - A replay re-derives every payload byte for byte from the bundle alone, and checks the chain of parents.
  - Two runs give the same state root (bitwise determinism).
  - A reused ticket occurrence with another tare reaches the caller as the ledger's REF-532, unchanged.
- **An independent implementation.** `tests/e2e/bd-027/card_check.js` computes the card in node with BigInt
  rationals and wrote the golden `crates/fwaste-verify/tests/golden/thin_trace_card.json`. The Rust card must equal
  it byte for byte, and `run.sh` rechecks it.
- **Tests:** 8 ADR-VER-04 steps and a 64-case property over AUF intervals, λ intervals, prices and tickets. The card
  is robust exactly when the exact margin excludes zero, and the debit always brackets the mass.
- **Does not claim.**
  - Discounting, the life set and KA-WST-60..62's robust price ($61.78/st) are BD-084a's. This card is undiscounted and
    per cubic yard.
  - No `fwaste` verb carries the trace.
  - It cannot close until BD-022 and BD-023 close and `fwaste-gaterun` reruns it.
- **Gate run.** The 9 tests pass on an rch worker. `bash tests/e2e/bd-027/run.sh` passed on its first try: the node
  check, then 8 ADR-VER-04 steps logged under one run id. Workspace clippy with `-D warnings` is clean, and
  `cargo test --workspace` passed 288, 0 failed.
- **Mutation check.** Five mutations, one per run, with both sources restored byte-identical. A test failed for every
  one:
  - an interval's low end rounded to nearest rather than down;
  - a robust card answering the wrong action;
  - the debit naming no parent ticket;
  - REF-124's `<dk>` placeholder left unbound;
  - REF-124 carrying another code's number.
- **Not independently verified.** The node leg and the Rust leg were both written in this session, so they are two
  implementations from one author. E124's own figures (1.25 M cy, $18/cy, $22.5M) are the outside check.

### The gate runner: `fwaste-gaterun gate` signs what `fwaste-verify record` checks (BD-028, in progress)

ADR-VER-02 lets a gate PASS count only when an independent runner produced it: on a clean checkout at a pinned
commit, running a command the runner itself registers, and signed so that `fwaste-verify` can check it offline.
BD-021 built the checking half. This slice adds the writing half, so the bootstrap closures can now be rerun as signed
`GateRecord`s instead of self-run bundles.

**Delivered capability** ([`gaterun.rs`](crates/xtask/src/gaterun.rs), binary
[`fwaste-gaterun`](crates/xtask/src/bin/fwaste-gaterun.rs))
- **A private runner home.** `fwaste-gaterun init --runner <id> --home <dir>` creates the home with mode 0700 and
  an Ed25519 seed from the operating system (`key`, mode 0600). An existing key is never replaced. The home also
  holds the runner id and `commands.json` (`fwaste.gaterun_commands.v1`), which maps each gate to its argv, class,
  rung, milestone and timeout. A home or key readable by any other account is refused. `fwaste-gaterun key` prints
  the public key and the trust-file row for the operator to add.
- **`fwaste-gaterun gate <id> [--repo] [--commit] [--out]`:**
  - clones the repository with `--no-hardlinks --no-checkout` into a fresh directory under the home;
  - checks out the pinned commit (default `HEAD`) detached, so uncommitted edits never reach the run;
  - runs the registered argv only, never a command from the checkout, and kills it at its timeout;
  - writes the full output as `log` and a signed `record.json` with all 14 body fields (`closure` is the
    `Cargo.lock` digest, `toolchain` is `rustc --version`);
  - removes the scratch checkout.

  It exits 0 on pass, 4 on fail (the record is still written and signed), 2 for usage and 5 for missing input,
  each with one `FMT-ENV-1` envelope. `fwaste-gaterun gate <id>` is REF-536's registered next action, which is now
  runnable.
- **Where it lives.** A binary of the `xtask` package, not an eighth M0 crate. The §46.2 atlas already gives `xtask`
  "gate records", and GATE-SCOPE-01's cap of 7 main crates at M0 stays as written. The plan's ADR-VER-02 and atlas
  row now say so, and `scope.toml` lets `xtask` use `ed25519-dalek`. `fwaste_verify::gates::is_runner_id` is now
  public, so both halves use one definition of a runner id.
- **Tests** (`crates/xtask/tests/gaterun.rs`, 11). Each builds a real git repository and a real runner home under
  `CARGO_TARGET_TMPDIR` and runs real child processes. They cover:
  - a passing gate whose record `fwaste-verify` accepts, and a failing one that verifies but does not count;
  - an uncommitted file that would have made the gate pass, which never reaches the checkout;
  - a changed log, or a record checked against another commit, which no longer verifies;
  - a command stopped at its timeout;
  - unregistered gates, unknown and symbolic commits, a record never written over;
  - group-readable homes and keys refused, and a key never replaced;
  - eleven malformed registrations;
  - the binary end to end, with `fwaste_verify::cli` accepting what it signed.
- **Generator fix** (f20b1cd). `gen.py` chose a bead's "Section purpose" among tied sections in set order, which
  varies with `PYTHONHASHSEED`, so BD-011 flipped between §12 and §9 from run to run. Ties now go to the section of
  the bead's first ADR by id. Seven seeds give one `spec.json`.
- **Does not claim.**
  - **Independence.** The runner is independent only when its home belongs to an account the code's author cannot
    read. This build refuses a home other accounts can read, but it cannot know who holds the account it runs in.
  - **The rest of BD-028.** Still missing: `ka run`, `e2e` and `monitor`; input manifests in `inputs`; a toolchain
    identity beyond `rustc --version`; registration in dsr.
- **Gate run.** All 11 runner tests pass on an rch worker, which runs them as root; mode bits are checked as
  written. Workspace clippy with `-D warnings` is clean, and `cargo test --workspace` passed 279, 0 failed.
- **Mutation check.** Eight mutations, one per run, with the source restored byte-identical. A test failed for every
  one:
  - the command run in the working tree instead of the clean checkout;
  - an unregistered gate running the first registered command;
  - the timeout never enforced;
  - a group-readable home or key accepted;
  - the signature over the wrong bytes;
  - exit status 1 recorded as a pass;
  - a record written over;
  - the log digest taken over the lockfile.

  The eighth first hit a dropped SSH session and was rerun.

### Census and inclusion proofs, checked offline: `fwaste-verify census` (BD-021)

ADR-LEDGER-04 separates two questions: is a ticket *included* in a monthly fold, and is the fold *complete* for its
population? The ledger answered both in-process, but no offline check could. This slice adds them to the verifier,
re-implemented from the record format without linking the ledger.

**Delivered capability** ([`census.rs`](crates/fwaste-verify/src/census.rs))
- **`fwaste-verify bundle`** now also checks:
  - every fold (`folds/<name>.json`);
  - its census manifest (`census/<name>.json`, as `fwaste_ledger::census` writes it);
  - every inclusion proof (`proofs/*.json`).

  All three must be attested by the bundle manifest.
- **What fails, and how:**
  - A proof that does not reach its fold's root is FWASTE-REF-530.
  - A fold with no census is FWASTE-REF-509, and so is one that disagrees with it on any of month, dates, keys,
    contents, duplicates, exclusions, count or control totals.
  - A fold that misstates its own root, count or net total is also FWASTE-REF-509.

  The report counts `folds_complete` and `proofs_verified` separately: inclusion is never reported as completeness.
- **`fwaste-verify census <manifest>`** checks one fold against its census on its own. It is REF-509's registered
  next action, and the refusal now names the manifest path.
- **Tests** (`tests/census.rs`). Folds, manifests and proofs come from the real ledger.
  - **Every defect GATE-LEDGER-01 names is folded honestly by the ledger,** so every proof still reaches the root:
    an omitted ticket, an aliased duplicate, a ticket moved across the month boundary, a dropped reversal, and
    altered contents. The verifier refuses each as incomplete. It agrees with the ledger's own `check_census` on
    every case, and with the ledger's manifest id and fold root on the complete one.
  - Also covered: forged and side-flipped proofs, a fold with no census, a census with no fold, unlisted and edited
    fold files, and the binary's exits.
  - A 32-case property test over generated populations: the honest fold verifies with every proof, and dropping
    any one ticket is refused.
- **INV-P13 property.** A further 32-case property (`gate_verify_01.rs`): any non-decreasing run of transaction
  times verifies, and moving one record before its predecessor is refused.
- **Refusal ownership corrected** in the bead generator, so BD-021 now implements REF-530 and REF-536. The word
  match had assigned three refusals to BD-021 because their next actions name `fwaste-verify`, but each belongs to
  the bead that raises it:
  - REF-540 (`plan check`) to BD-008, whose deliverable it is;
  - REF-605 (terminal-mark table digests) to BD-020, which writes the mark tables;
  - REF-603 (outcome not yet released) to BD-108, which owns releases.

  `coverage.py` still finds all 248 codes in some bead.
- **Gate run.** Workspace clippy with `-D warnings` is clean, and `cargo test --workspace` passed 268, 0 failed. The
  first attempt of each landed on the worker with rustc 1.93.1 and was rerun elsewhere.
- **Mutation check.** Six mutations, one per run, with the sources restored byte-identical. A test failed for every
  one:
  - a fold never compared with its census;
  - every proof accepted;
  - a fold's stated root and count never compared with its own tickets;
  - control totals never compared;
  - fold files read without manifest attestation;
  - transaction time allowed to step back.

### Signed gate records, checked offline: `fwaste-verify record` (BD-021)

Under ADR-VER-02, a gate PASS counts only when it comes from the independent runner as an "authenticated
`GateRecord`". The plan never said how a record is authenticated. Until that was settled, no record could be written
or checked, and the verifier, the runner (BD-028), the bead-closure audit (BD-022) and every evidence-backed closure
behind them stayed stuck. This slice makes the decision and builds the verifier's half.

**Decision** (plan ADR-VER-02, amended; owners may reverse it)
- **Ed25519.** The runner signs `fwaste\0gate_record\0v1\0` followed by the canonical record body.
- **The trust root is a file the operator holds, never the record.** `fwaste.gate_trust.v1` lists each authorized
  runner key with a half-open interval `[from, until)`, so a key can be rotated, plus the registered command ids.
- **What "std-only" means for the verifier:** no network, subprocess or source checkout. Its dependencies are now
  `fwaste-wire`, `fwaste-core`, `sha2`, `serde_json` and `ed25519-dalek`, used for verification only.
  - `ed25519-dalek` 2.2.0 was already in `Cargo.lock` through another crate, so the closure gains no new package.
  - Its `registries/scope.toml` row names `fwaste-verify` as its only user.

**Delivered capability** ([`gates.rs`](crates/fwaste-verify/src/gates.rs))
- **`fwaste-verify record <dir> --gate <id> --checkout <commit> --trust <file>`** checks a record (`record.json`
  plus the full `log`) as evidence for that gate at that checkout. The record must:
  - be for the named gate and the named checkout;
  - name a registered command id and carry no field a runner does not write;
  - be signed by a key the trust file authorizes for its runner at the record's instant;
  - carry the log that was signed.

  Any failure is FWASTE-REF-536 (exit 8), with one finding per failed check. Its next action,
  `fwaste-gaterun gate <id>`, names the gate.
- **A record that verifies but did not pass does not count.** The report carries `counts: false` for `fail`,
  `pending` and `pass_self_verified` (PM-8). The record id a closure cites is the digest of `record.json`.
- **FWASTE-REF-536 joins the core refusal codes.** `fwaste-verify` now has one CLI entry point (`cli`) shared by
  `bundle` and `record`.
- **Tests** (`tests/gate_records.rs`), with real keys: an authorized runner key, a rotated successor and an author
  key the trust file does not list. Each attack GATE-VERIFY-01 names is planted on a record that verifies, and each
  must be refused for its own reason:
  - a forged PASS: a failing result rewritten after signing, or a signature lifted from another record;
  - an altered or missing log;
  - another checkout or another gate;
  - a hostile command: shell text in the command id, or an `argv` field signed by the real runner key;
  - stale or premature authorization, at both interval edges, and a retired key signing inside its successor's
    interval;
  - self-signed author evidence, under the author's own name or the runner's.

  Also covered:
  - malformed fields and non-canonical bytes;
  - the trust file's own checks;
  - a 64-case property test: every single-byte change to a verifying record is refused;
  - the binary's exits: 0 verified, 8 refused, and 2 for each usage error.

  The binary test found one real defect before commit. FMT-ENV-1 fixes the result kinds, and the first version
  reported `kind: "gate_record"`, so the binary refused to print its own success envelope. It now reports
  `kind: "report"` with `report: "gate_record"`.
- **An independent implementation agrees.** The fixture under
  [`tests/fixtures/gate_record`](crates/fwaste-verify/tests/fixtures/gate_record) was written by node's own Ed25519
  and SHA-256 ([`gate_record_check.js`](tests/e2e/gate-verify-01/gate_record_check.js)), with no FrankenWaste code.
  - `fwaste-verify` verifies the fixture.
  - Rust signs the same body to the same bytes. Ed25519 is deterministic, so this confirms the signing message, the
    canonical encoding and the digests match across two implementations.
  - The e2e script [`bd-021.sh`](tests/e2e/gate-verify-01/bd-021.sh) has node check the fixture and two planted
    copies, one with a body edited after signing and one with an altered log. Each step prints one ADR-VER-04 line.
- **Gate run.** Workspace clippy with `-D warnings` is clean, and `cargo test --workspace` passed 260, 0 failed.
- **Mutation check.** Seven mutations, one per run, with the source restored byte-identical after each. A test failed
  for every one:
  - any key may sign under a runner's name;
  - authorization intervals ignored;
  - the log never compared;
  - another checkout accepted;
  - unregistered command ids accepted;
  - unknown body fields accepted;
  - the signature never checked.
- **Not here yet** (as of this slice). BD-021 stayed open for `census` and inclusion proofs (since landed, above),
  `plan check` (REF-540), `beads audit` and REF-603/605. REF-540, REF-603 and REF-605 have since moved to the beads
  that raise them. The runner that signs records is BD-028.
- **Closed** on its bootstrap bundle `evidence/bootstrap/BD-021/` (f9f8356, source 783541f). The bundle holds 31
  tests and the node cross-implementation leg: 25 ADR-VER-04 steps, checked with `shasum -a 256 -c`. It was
  self-run on an rch worker and not independently verified; `fwaste-gaterun` reruns it. `beads audit` belongs to
  BD-022. Disclosed in the close reason:
  - REF-532 cannot reach an exported bundle, so the verifier reports a reused occurrence as REF-530;
  - there is no cargo-fuzz harness, and byte-flip property tests stand in.
  - Getting to a passing run: a worker's SSH session dropped one attempt, and the bundle check read the bundle the
    run was still writing. 783541f now skips exactly that bundle (`FWASTE_BOOTSTRAP_BEAD`).

### The forecast registry from the CLI: `forecast show` and `forecast monitor` (BD-030, BD-016, in progress)

BD-016's registry and scorer were finished and tested in `fwaste-ledger`, but nothing outside the library could read
them. The module's own header said the `fwaste forecast` verbs were "not here yet". The two read verbs are now built.

**Delivered capability** ([`forecast.rs`](crates/fwaste-cli/src/forecast.rs))
- **`fwaste forecast show <run> [--forecast <key>] [--as-known-at <t>]`** lists every forecast the ledger at `<run>`
  held at the cut, or the one named. Each comes with:
  - its frozen record;
  - its time witness: strength, sequence, root and transaction time;
  - its resolutions, each with its exact score;
  - whether it may back an internal and a public prospective claim. A backtest backs neither (FWASTE-REF-206). A
    public claim needs an anchor outside the ledger, which no registration has yet (FWASTE-REF-216, OPEN-FCST-1).

  A resolution committed after the cut does not appear (INV-P13). A key the ledger does not hold is missing input
  (exit 5), with a next action that lists the forecasts it does hold.
- **`fwaste forecast monitor <run> --monitor <file> [--as-known-at <t>]`** evaluates a declared monitor
  (ADR-FCST-03): model, baseline, vintage, fewest pairs and threshold. It returns `insufficient`, `within` or
  `breached`, with the paired mean excess as an exact decimal and what the state does to the model's claims.
- **One cut flag for ledger reads.** `replay`, `forecast show` and `forecast monitor` share one helper.
  `--as-known-at <t>` is the cut, and `--as-of` on a ledger read is a usage error that names it.
- **Plan §11.3** names the verbs' arguments; the beads were regenerated from it. `forecast register` and
  `forecast score` record effects. They wait for plan-bound commits and mandates (BD-033).
- **Tests**, all passing remotely: 2 new end-to-end tests over a registry that `fwaste-ledger` writes. It holds a
  model and its declared baseline for February to April 2027, each resolved at first release, and a labelled
  backtest.
  - The scores are checked against hand-computed CRPS values. The model scores 1940, exactly; the baseline scores
    6.666666666666666667, flagged inexact.
  - The monitor is checked in all three states. Its mean excess is 1933.333333333333333333 = 5800/3 at 18 places.
  - Also covered: the cut, the key filter, every refusal and usage path, and the next action, which the test runs.

  Workspace clippy with `-D warnings` is clean, and `cargo test --workspace` passed 248, 0 failed.
- **Mutation check**, one mutation per run, sources restored byte-identical. Each failed a test:
  - every audience judged as internal;
  - `--as-known-at` parsed and then ignored. This also failed replay's test;
  - an unknown key answered with an empty success;
  - the monitor judging the head instead of the cut.

### `fwaste robot-docs`, the index an agent starts from (BD-030, in progress)

BET-5 bets that a fresh agent completes the FL-1 journey from `fwaste robot-docs` alone, and journey J1 begins
with it. Until now that command answered "not implemented".

**Delivered capability**
- **`fwaste robot-docs`** returns:
  - the four worlds, with `sim` the only one this build runs in;
  - the grammar and the four global flags;
  - the verbs registered by this build's milestone: their count, how many are built, and their groups by first
    word;
  - every `robot-docs` topic, with whether it is built;
  - the refusal count.

  Its next actions point at `robot-docs verb list`, `robot-docs refusals` and `robot-docs units`, and the test
  runs each one. Everything is read from the registries.
- **Tests**, all passing remotely: 1 new end-to-end test, which makes 13. It checks the worlds, the verb counts
  against the registry, the groups summing to the total, each topic's built flag, the refusal count, and runs
  every pointer. Workspace clippy with `-D warnings` is clean, and `cargo test --workspace` passed 246, 0 failed.
- **Mutation check**, one mutation per run, sources restored byte-identical. Each failed the new test:
  - every world claimed to run in this build;
  - the topic list cut to the index itself.

**Not in this slice:** the legible nouns of §44.4. Each is meant to be defined with units, support and the verbs
that act on it, and no registry holds that yet. `robot-docs nouns` stays unbuilt rather than guessing.

### Exact unit conversion from the CLI, as checked claims (BD-030, in progress)

`fwaste-core`'s units module had the exact identities (KA-WST-01) and the basis refusals, but no command reached
them. `fwaste units convert` and `fwaste robot-docs units` now do. A conversion result is the first CLI output
that is a claim rather than a report, and the tests run GATE-CLAIM-01's check on every one.

**Delivered capability**
- **`fwaste units convert --from <q> --to <basis> [--density <claim>]`**
  ([`units.rs`](crates/fwaste-cli/src/units.rs)). A quantity is written `<literal> <unit> [<qualifier>]`
  (`12.5 st`, `2000lb`, `40 cy loose`, `1000 kg dry`), and a basis `<unit> [<qualifier>]`.
  - The arithmetic is exact rational. A value that terminates within 10⁻¹² of the target unit is a point:
    12.5 st is 11.33980925 t. One that does not is a certified enclosure one 10⁻¹² quantum wide: 1000 kg is
    [2204.622621848775, 2204.622621848776] lb. No value is rounded into place.
  - The result is a `value` claim: the representation, the source quantity as an exact `{amount, quantum, unit,
    basis}`, a basis vector, evidence class `derived` and a known, current, consistent, visible knowledge state.
    Every success in the tests passes `claimcheck::check_result` with no violation.
  - Refused, each with its registered exit (3) and next action:
    - a bare "ton" on either side: FWASTE-REF-100;
    - a volume with no state, or converted into another state: FWASTE-REF-101;
    - a change of mass basis such as `as_received` to `dry`: FWASTE-REF-103;
    - mass to volume, or volume to mass, without a density: FWASTE-REF-906. Its next action,
      `fwaste robot-docs units`, runs.
  - With `--density <claim>` named, the answer is a usage error. This build has no claim store to read the claim
    from (BD-013).
- **`fwaste robot-docs units`** prints the grammar, every unit with its spellings and exact size, the refused
  spellings, the mass bases, the volume states, the rules and three examples. The test parses every listed
  spelling and state with the real parsers and runs every example, so the page cannot drift from what the
  command accepts.
- **Tests**, all passing remotely: 3 new end-to-end tests of the binary, which make 12. Workspace clippy with
  `-D warnings` is clean, and `cargo test --workspace` passed 245 tests, 0 failed. The doc-command and AGENTS.md
  tests pass on the final README.
- **Mutation check**, one mutation per run, sources restored byte-identical. Each failed its own test:
  - a value that does not terminate rounded into a point;
  - a change of mass basis converted silently;
  - a volume converted into another state;
  - mass to volume refused under REF-141 instead of REF-906;
  - the units page listing a spelling the parser does not read.

**Fixes**
- The CLI tests' step lines did not follow AGENTS.md's ADR-VER-04 schema, though the slice-1 entry below says they
  did. They now carry `log`, `gate`, `bead`, `run_id` (from `FWASTE_E2E_RUN_ID`, as in the verifier's tests),
  `step`, `command`, `exit_code`, `envelope_digest` (the SHA-256 of the envelope bytes), `duration_ms`,
  `refusal_codes` and `next_actions`.

**Choices the plan leaves open, for owners to confirm:**
- The quantity grammar above.
- REF-906 for any mass ↔ volume conversion without a density. The catalog's REF-141 ("tons ↔ yd³ via a density
  with no named state") is about a density that lacks a state, not a missing density.
- REF-103 for a change of mass basis.
- `as_stated` as the basis label when the quantity names none.

### Portable receipt bundles and the refusal list from the CLI (BD-030, in progress)

IW-10 says an auditor verifies receipts offline. Until now the only code that wrote a bundle for
`fwaste-verify` was glue inside the verifier's own tests. `fwaste receipt export <run> --out <dir>` now writes one
from a real ledger. `fwaste robot-docs refusals` lists every refusal code and says which next actions this build
can run.

**Delivered capability**
- **`fwaste receipt export <run> --out <dir>`** ([`export.rs`](crates/fwaste-cli/src/export.rs)) writes:
  - the ledger's committed prefix, copied by BD-015's `journal::backup`: the journal, the CAS objects, and the
    retention and hold logs;
  - one receipt per committed effect, with its key, sequence number and the state root after it;
  - `MANIFEST.sha256` over every other file.

  The bundle is then read back by `fwaste-verify`, which re-implements the journal format and shares no code with
  the ledger's writer. Only a bundle it accepts is reported as exported, with the verifier's counts and a next
  action `fwaste-verify bundle <dir>` for the auditor. The same ledger exports to byte-identical manifests. A
  destination that is not empty is refused (exit 2) and left untouched, and a ledger whose journal was altered is
  refused with FWASTE-REF-531 (exit 8).
- **`fwaste robot-docs refusals`** lists all 248 registered codes with their exit, condition and next action. Each
  `fwaste` next action names the verb it resolves to and whether this build runs it. Today 1 of the 77 does:
  REF-535's verb list. The test runs every next action reported as runnable, so that check grows as verbs are
  built. It is the first piece of GATE-CORE-02's "every `cmd` action runs in a test" arm.

- **Tests**, all passing remotely: 3 new end-to-end tests of the binary, which make 9. Workspace clippy with
  `-D warnings` is clean, and `cargo test --workspace` passed 242 tests, 0 failed. GATE-SCOPE-01's
  real-repository check passes with `fwaste-cli` now depending on `fwaste-verify` and `sha2`.
- **Mutation check**, one mutation per run, sources restored byte-identical. Each failed its own test:
  - the receipts never written;
  - each receipt naming the wrong sequence number. The export's own verification refused it (exit 8,
    FWASTE-REF-531) before the test's separate verifier ran, so that step does work;
  - no refusal next action reported as runnable.

  A first attempt at this check was lost: read errors on the scratch volume stopped all three runs before cargo
  ran. The runs above are the rerun.

**Fixes**
- Plan §13.4: `fwaste receipt export <run>` named no destination. It is now `fwaste receipt export <run> --out
  <dir>`, with `--out` required in `registries/verbs.toml`. The CLI writes only where it is told to.
- AGENTS.md's layout table listed only `xtask` and `scope.toml`. It now names the M0 crates and the verb and
  refusal registries.

**Not in this slice:**
- A refusal next action with a placeholder other than `<m>` has no binding in the test yet. The test fails, naming
  the placeholder, as soon as such an action becomes runnable.

### The verb registry and the `fwaste` binary (BD-030, in progress)

Until now no agent could type a `fwaste` command: the plan names 218 distinct command strings, and nothing parsed
them. [`registries/verbs.toml`](registries/verbs.toml) now registers every verb the plan, README, AGENTS.md and
docs name: 252 verbs, 58 of them at M0. The new crate [`crates/fwaste-cli`](crates/fwaste-cli/src/lib.rs)
builds the `fwaste` binary from that registry.

**Delivered capability**
- **One source (ADR-SURF-01).** `xtask::verbs` checks the registry for:
  - unique ids, with each id equal to its words;
  - lowercase words;
  - flags written `--name` or `--name <value>`, with no verb redefining a global flag;
  - required flags among the verb's own flags;
  - bare `fwaste` registered as `triage`.

  It then generates [`crates/fwaste-cli/src/verbs.rs`](crates/fwaste-cli/src/verbs.rs), with the milestone
  `registries/scope.toml` declares. The `verb_registry` test fails while that file differs from the registry, and
  prints the regenerated file.
- **The grammar (ADR-SURF-02 rule 1)** in [`grammar.rs`](crates/fwaste-cli/src/grammar.rs):
  - the longest registered words win (`replay diff`, then `replay <run>`), and bare `fwaste` is triage;
  - global flags (`--json`, `--plan`, `--as-of`, `--commit`) may stand anywhere;
  - `--name value` and `--name=value` both work;
  - an unknown word gets the nearest registered word. The envelope carries the corrected command as a runnable
    `cmd` next action.
  - a usage error names the argument or flag to add (rule 3).
- **Dispatch** in [`run.rs`](crates/fwaste-cli/src/run.rs). Every outcome is one checked `FMT-ENV-1` envelope, and
  its exit is the process exit.
  - A verb registered for a later milestone is refused with FWASTE-REF-535. Its next action,
    `fwaste robot-docs verb list --milestone M0`, runs and exits 0.
  - A registered verb this build does not implement yet gets exit 2, naming its milestone and plan section.
  - `--plan` on a read returns its plan (the verb alone, no effects) without running it.
- **Two verbs run:**
  - `fwaste robot-docs verb list [--milestone <m>]` lists the verbs registered by a milestone, with each verb's
    command line, section and whether it is built;
  - `fwaste replay <run> [--as-known-at <t>]` wires BD-015's replay to the CLI. It re-derives every root of the
    ledger at `<run>` and re-hashes its payloads; a mismatch is FWASTE-REF-531, exit 8. With `--as-known-at`, it
    lists the records the ledger held at that cut, and the head after them.
- **GATE-SURF-01's parse arm** ([`tests/doc_commands.rs`](crates/fwaste-cli/tests/doc_commands.rs)) parses
  against the registry:
  - every `fwaste …` command in the plan, README.md, AGENTS.md and docs/, including spans that wrap lines and
    commands inside fenced blocks;
  - every refusal next action.

  Synopsis notation (`a|b`, `[optional]`, `<value>`) is read; required inputs are not demanded of prose. Planted
  synonyms and strays fail.
- **GATE-SCOPE-01's verb rule is wired.** The real-repository allowlist test now passes the CLI's built verbs as
  `--exposed-verbs`. Each must be registered at or before the current milestone (FWASTE-REF-535). Until now that
  rule had no input.
- `fwaste-core`'s `RefCode` gains FWASTE-REF-535 (exit 2, next action `fwaste robot-docs verb list --milestone
  <m>`).
- **Tests**, all passing remotely:
  - `fwaste-cli`: 2 unit tests, 5 grammar tests, 3 doc-command tests and 6 end-to-end tests of the binary. Each e2e
    step logs one ADR-VER-04 JSON line;
  - `xtask`: 3 registry unit tests, and `verb_registry`, which holds the generated table to the registry;
  - workspace clippy with `-D warnings` and `cargo test --workspace`: 239 tests, 0 failed.
- **Mutation check**, one mutation per run, sources restored byte-identical. Each failed its own test:
  - no "did you mean" ever found;
  - the milestone check skipped;
  - an unregistered flag accepted by the parse arm;
  - extra positional arguments accepted by the parse arm;
  - a replay mismatch reported as success;
  - `--as-known-at` ignoring its cut;
  - a verb allowed to redefine a global flag;
  - REF-535's next action left with its placeholder unbound.

**Fixes (plan amendments, synonyms the parse arm would refuse)**
- The persona table's `fwaste card` is `fwaste decide card <class>` (the verb id in Appendix H.1).
- §44's verb list named both bare `fwaste` and `fwaste triage`. Bare `fwaste` is triage (ADR-SURF-03), so
  `fwaste triage` was removed.
- REF-252's next action `fwaste source licence <src>` is `fwaste source rights <src>`.
- REF-257's next action `fwaste source drift show <src>` is `fwaste source drift <src>`, as §36 lists it.
  `registries/refusals.toml` and `fwaste-core`'s registry table were updated to match.
- §34's malformed synopsis `fwaste capital tuckin --witness|permit-option|…` is now two strings: the verb list, and
  `fwaste capital tuckin --witness`.
- §29's `fwaste incidents recover --plan <id>` gave the global `--plan` flag a value. It is now
  `fwaste incidents recover <id> --plan`: the recovery plan, without effects.

**Not in this slice; BD-030 stays open:**
- GATE-SURF-01's schema arm: per-verb JSON schemas, examples and refusal KAs. Triage within 1 s is BD-031.
- A human rendering on a terminal: output is JSON either way.
- Worlds, mandates and principals (BD-033): every envelope says `sim` and names no principal.
- `--as-of` on `replay`: it is refused, pointing at `--as-known-at`. No valid-time cut exists for a run.
- The other 56 M0 verbs.
- Registry values that are the bootstrap's guesses, for owners to refine:
  - **Milestones** come from a rule. A verb takes the earliest bead that names it in its title, deliverable or
    gates. Failing that, it takes the earliest bead owning the plan section that declares it. Owner filings are
    excluded, and `job.*` was set to M1 by hand.
  - **Arguments.** A synopsis's trailing arguments were applied to every alternative it lists, so a few verbs
    accept more than they will (`school status` takes `<n>`).

### Later billing postings, global placement components and source-bound execution (BD-064 / BD-070 / BD-136)

The v4 operator sample profile adds an explicit invoice posting window for the
fixed-charge screen. An authoritative invoice or credit posted after the service
month can contribute to that service cohort without changing native posting-month
invoice totals or controls. The window must contain the entire native month and
end by the knowledge cut; known applicable unassigned or excluded adjustments
withhold candidates. Source-marked support copies remain reference-only, while
authoritative late postings are retained with a supporting projection disposition.
The new synthetic CLI fixture reconciles a $198 native control and $25 in later
signed observations, preserving $20 customer-direction and $15 operator-direction
contrasts with disputes and missing evidence still explicit.

Placement comparisons now use one global namespaced graph across declared source
pairs. Previously a shared 10-short-ton placement could falsely agree separately
with two independent 10-short-ton ticket sources. It now yields one 20-to-10
component. Conversely, one 10-short-ton ticket split across two 5-short-ton
placement sources balances once. The v2 placement subreport holds canonical
numeric components at its top level; per-join reports retain topology only.
Cross-source ambiguity and invalid evidence remain blockers, and component
overflow produces an explicit null result.

The CLI now compiles its fixed evaluator modules directly from bounded regular
source files, refusing symlinks and nonregular sources without blocking. It ignores
timestamp-valid bytecode caches and compares compiled-source digests with the
evidence fingerprints. A reproduced stale-cache case previously changed a result
while replay falsely reported matching source semantics; the regression now uses
real subprocesses and poisoned caches for every imported evaluator module.

Independent regression tests and multiple fresh-eyes reviews cover source overlap,
late adjustments, knowledge cuts, unchanged native controls, global graph counts,
exact arithmetic, hostile source paths and full saved-report replay. The inspector
version is 0.6.0. The full operator-sample suite passes all 307 tests, and
`git diff --check` passes. These owner-side capabilities do not close production gates,
authenticate operator consent, establish physical conservation or claim cash/lift.

### Portable sample evidence and computational replay (BD-136, in progress)

Every successful sample inspection now binds its full report, exact source
inventory and supported evaluator semantics in a portable evidence record.
The new read-only replay command checks current independent authorization,
reloads the original inputs and recomputes every report section. Rehashed edits
to totals, findings or claim flags still fail computational comparison.

The semantic manifest fixes the local evaluator-file closure and Python runtime
profile; an artifact cannot supply imports, commands or execution paths. Typed
canonical JSON preserves false-versus-zero distinctions. Only original receipt
time and authorization digest are excluded from deterministic comparison, while
remaining bound in the stored report, so a renewed valid grant can replay without
reviving expired authority. Inputs and artifacts are bounded and opened read-only.

Portable evidence contains no copied CSVs, grants or code. Reproduction does not
authenticate historical consent, establish source completeness, supply an
independent runner attestation or close a production verification gate.

### Fixed-charge billing screen (BD-070 / BD-071 / BD-136, in progress)

The v3 operator-sample profile adds versioned structured clauses and explicit
service/clause and invoice/clause relationships. Fixed rates evaluate against
actual service quantities without requiring an index, with effective intervals,
rule editions, account/agreement boundaries and exact monetary arithmetic.
Older sample profiles retain their schema and behavior.

The report screens both recorded-charge discrepancy directions, nets distinct
credit/refund observations, and excludes disputed comparisons from candidate
totals. Missing evidence remains unknown. Ambiguous assignments, wrong billing
windows, supporting quantities and unassigned potential contributors block the
affected comparison rather than manufacturing a zero or multiplying a charge.
Relationship and clause corrections preserve earlier knowledge-cut reports.

A separate 27-row synthetic CSV package exercises the actual CLI: a $20 customer
candidate, a $15 operator candidate after credits/refunds, a disputed $20
difference excluded from totals, and two cases with missing counterparts. Unit
and CLI tests cover exact quantities, revision history, boundary conditions,
both directions and report privacy. These are detected source comparisons;
collected cash, billing entitlement, production admission and gate closure
remain unclaimed.

### Ticket-to-placement recorded-amount comparison (BD-064 / BD-136, in progress)

The sample report now compares exact recorded mass over projected ticket/placement
components. Split, merged and many-to-many relationships count each native
observation once. Missing counterparts and estimates remain incomplete; compatible
recorded amounts retain their signed difference. Placement roles preserve Waste,
Adc and DailyCover mass, and supporting records, unresolved in-motion qualification,
inferred candidates and invalid current relationship evidence block affected
comparisons. Future evidence cannot poison an earlier comparison.

Ticket and placement parsing share one exact mass validator. Qualification is
counted once per dataset, with source row references and bounded component detail
that preserve complete population counts. The synthetic example now identifies two
agreements and an unmatched 5-short-ton ticket. New independent tests exercise
graph multiplicities, historical changes, malformed observations, source privacy
and truncation. These are recorded-amount comparisons with conservation and
airspace claims false; production ingestion and the physical-flow gates stay open.

### Versioned operator relationships (BD-136, in progress)

The sample inspector now accepts a v2 profile with revision chains and voids for
relationship observations. A corrected endpoint or evidence method replaces the
older link only when that correction is known. A retraction removes the current
link while preserving earlier reports. Historical endpoints are checked only
after the fold, so repaired links leave no stale orphans and broken corrections
cannot fall back to obsolete links.

The entity and relationship paths share one revision-chain implementation with
an explicit disposition for every physical row. V1 immutable-link packages retain
their original schema and behavior. New loader, adversarial history and real CLI
tests cover endpoint corrections, method changes, voids, knowledge cutoffs,
conflicting/branched/cyclic histories, duplicate delivery and row accounting.
CLI test files are retained under the repository's test scratch path.

### Operator sample preflight (BD-135 / BD-136, in progress)

The April operator-data request now has an executable contract in
[`tools/operator_sample/`](tools/operator_sample/), documented in
[`docs/field/operator-sample-contract.md`](docs/field/operator-sample-contract.md):

- `verify` checks a separate owner-reviewed authorization before opening CSV exports. The grant is bound to
  the tenant, sample and exact manifest; write scopes, expired grants and cross-tenant use refuse. File hashes,
  declared row counts, explicit mappings and bounded local paths are checked against the bytes actually read.
- `inspect` projects source revision chains at an explicit knowledge cutoff. Duplicate redelivery, corrections,
  voids, future evidence, supporting records and conflicting histories have separate row dispositions.
- Ticket mass uses exact micrograms and preserves signed gross-minus-tare-minus-net residuals. Invoice lines use
  exact signed decimal amounts separated by currency, price basis and line kind. Neither amount is summed over
  joined rows. Source controls reconcile against the selected primary population; they do not prove a census.
- `JoinReport` distinguishes direct, attested and inferred evidence, unmatched records, orphan edges and degree
  distributions at each endpoint. Observed many-to-many membership never manufactures per-account mass.
- A fully synthetic CSV package and adversarial loader, analysis and subprocess tests exercise the actual CLI.
  Tests run with `timeout -k 10 300 python3 -m unittest discover -s tools/operator_sample -p 'test_*.py' -v`.

The tool is a Python standard-library owner utility, like the public-data capture tooling. It writes no source
data, has no source-system credentials and emits tenant-private JSON on stdout. It does not implement the
production Rust ingest workspace, authenticate a consent signature, create a verification bundle or close
GATE-FIELD-02. The operator sample, dated signoffs and production integration are still required.


The first beads moved from plan to work: the day-1 capture of at-risk public data, the upstream ask set for
franken_accounting, and the workspace with its first checks.

**Delivered capability**
- **BD-000 day-1 capture tooling** ([`tools/week1_capture/`](tools/week1_capture/); bead
  [fw-94u.1](.beads/issues.jsonl)).
  - `inventory.toml` lists every GATE-DATA-01 source family in ADR-DATA-06's order, with the probed endpoints, the
    row counts the plan states, each family's at-risk reason and its alternate. It was committed before the
    capture ran
    ([`3b187e0`](https://github.com/Dicklesworthstone/franken_waste_management/commit/3b187e0)).
  - `capture.py` fetches each family with `wget --warc` and logs one ADR-VER-04 line per step. Envirofacts tables
    are paged at 10,000 rows from their captured COUNT; ArcGIS layers are paged by object id.
  - `report.py` verifies from the WARC bytes alone, never re-fetching. Per table it compares the server's count,
    the rows received and the distinct rows, and it rechecks the plan's stated counts against the captured rows.
    A missing or empty response is a failed fetch, never zero rows (INV-TWIN-8).
  - `finalize.sh` writes the evidence bundle and anchors its manifest with two RFC 3161 timestamp authorities
    (only the digest leaves the machine).
  - `tests/e2e/gate-data-01/bd-000.sh` verifies the bundle offline and plants three negatives: a tampered log, a
    missing file and a tampered manifest.
  - **Captured and closed.** Run `week1-20261201` fetched all ten families: 316 responses in 12 WARCs, about
    1.7 GB, kept in `data/week1/` and out of git.
    - The WARC-only report finds every gate family complete. It reproduces the plan's stated counts from the
      captured rows: 1,125 RY2023 landfills, 13,146 disposal rows, 32,877 historical rows and 421 MRFs.
    - The first report run caught its own wrong rule. Three GHGRP tables hold identical rows, so "distinct rows
      equal COUNT" failed complete tables. Completeness is now paging integrity: no row appears on two pages
      ([`d09e904`](https://github.com/Dicklesworthstone/franken_waste_management/commit/d09e904)).
    - The bundle's manifest was timestamped by freetsa.org and DigiCert at 2026-12-01 05:56:24 GMT. It verified
      offline 8/8, including the planted negatives. BD-000 closed on it under the bootstrap route. Its
      `GateRecord` comes when BD-028 and BD-021 exist.
- **BD-136a consent request drafted for the owner.**
  [`docs/field/BD-136a-consent-request-DRAFT.md`](docs/field/BD-136a-consent-request-DRAFT.md) asks one operator
  for a minimized, consented one-month sample and states what will and will not be done with it. It is not sent:
  the owner sends it by 2027-01-15, after counsel settles the terms (OPEN-FIELD-2).
- **BD-152 upstream ask set filed.** UA-FA-WM-01..18 went to franken_accounting as one issue,
  [franken_accounting#19](https://github.com/Dicklesworthstone/franken_accounting/issues/19). It is
  cross-referenced to franken_mining's FD-FA-nn, franken_aggregates' UA-FA-n and UA-AGG-n, and existing FA issues
  #5, #8, #9, #10 and #12. Neither sibling had filed its asks. The filing record is
  [`docs/upstream/franken_accounting_UA-FA-WM.md`](docs/upstream/franken_accounting_UA-FA-WM.md). The bead stays
  open until `fwaste-gaterun` can run the registered filing check (ADR-VER-05).
- **BD-152 filing check.** The retained body matches issue #19 byte for byte (re-verified against the GitHub API).
  Its filing record carries the GitHub issue ID, filer, UTC timestamp and body digest.
  `python3 -I tests/e2e/bd-152/check.py` checks that record offline and emits ADR-VER-04 output for BD-028 to
  consume. As the bead requires (`BD-152.md`: "each with its upstream cross-reference ... a check fails on a
  missing, duplicated or unreferenced ask"), it exits 8 on the filed record. UA-FA-WM-03 says "none (mining computes
  AROs in its pack)" and names no sibling ask. No FD-FA, UA-FA or UA-AGG ask covers ARO layers; the nearest
  context is franken_aggregates' known answer KAT-AGG-08 and franken_mining §18.6/§21. Whether to add those as
  references on issue #19 or to amend the bead to allow a reasoned "none" is an owner decision.
  `python3 -I tests/e2e/bd-152/test_check.py` passes 8/8 controls; the positive control uses a labelled synthetic
  reference. A Codex pane asked only for a read-only review wrote this check and committed it
  ([`f37b0b3`](https://github.com/Dicklesworthstone/franken_waste_management/commit/f37b0b3)).
  [`1b8d85d`](https://github.com/Dicklesworthstone/franken_waste_management/commit/1b8d85d) then loosened the check
  to accept a reasoned "none", against the bead's text, and wrongly called the synthetic control a defect. That
  change is reverted; the strict check stands.
- **The Rust workspace and its first checks** ([`Cargo.toml`](Cargo.toml), [`crates/`](crates/),
  [`AGENTS.md`](AGENTS.md)). Cargo builds run only on remote workers through rch. `AGENTS.md` holds the build,
  lint and test commands, and `xtask check-agents-md` runs them.
  - **BD-010 `xtask check-allowlist`** (GATE-SCOPE-01) checks every manifest in the repository against
    [`registries/scope.toml`](registries/scope.toml): crates, closures, dependencies, users, kinds and forbidden
    packages, by milestone. The self-check once counted fixture crates under a worker's target directory as
    strays. Build-output directories are now recognised by their `CACHEDIR.TAG` or `.rustc_info.json` marker, not
    by name.
  - **BD-010a `xtask check-agents-md`** runs the fenced `sh check` commands in `AGENTS.md` from a clean clone of
    HEAD. Each runs in its own process group with a timeout and logs one ADR-VER-04 line.
  - **BD-011 `fwaste-wire`**:
    - the `FMT-ENV-1` envelope with its invariants (ok iff exit 0; exit 3 names its refusal; typed next actions);
    - `NoClaimFlags`, whose eight flags serialize only as `false` and decode only from `false` (`compile_fail`
      doctests show `true` cannot be written);
    - exact quantities as `{amount, quantum, unit, basis}` decimal strings;
    - a canonical JSON encoder and a strict decoder: sorted keys, no duplicates, NFC, no floats, integers within
      ±(2^53 − 1).

    The §44.4 example envelope is a hand-written golden.
  - **BD-012 `fwaste-core`**:
    - `CustodyMass` in µg over the admitted input quanta (0.1 lb, 1 kg, 0.001 st, 0.001 t). A finer literal is
      refused (REF-126) or quantized with a typed `RoundingResidual`.
    - State-indexed volumes and density claims (intervals, never constants).
    - Explicit moisture, mass, energy, price and accounting bases.
    - `Money(i128)`, `PvMoney` and `ObjectiveConvention`.
    - Bitemporal `WasteTime` and the as-known-at read.
    - Ten refusal codes (REF-100, -101, -103, -120, -123, -126, -141, -173, -179, -906) that cross the wire in
      checked envelopes.

    GATE-CORE-01's suite covers:
    - KA-WST-01/02/03/66, computed in exact rationals and matched at the printed precision;
    - 10⁶ random tickets that round-trip with zero residual, singly and in aggregate (1.9 s);
    - INV-CORE-1..5 and INV-P13 as fixed-seed property tests, each oracle also shown a planted violation;
    - a REF-906 golden envelope, written independently in Python.

    REF-405 has no type in this crate to arise from. Fault injection does not apply to a crate without I/O.
  - **Verified on a remote worker.** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
    and `cargo test --workspace` pass: 88 tests (fwaste-core 40, fwaste-wire 17, xtask 31). The first full run
    caught a broken BD-011 test case. The escaped `"\u0041"` had been written as `"A"`, so the non-canonical case
    was in fact canonical.
  - **Closed on bootstrap bundles.** BD-010, BD-011 and BD-012 closed on
    [`evidence/bootstrap/BD-010/`](evidence/bootstrap/BD-010/), [`BD-011/`](evidence/bootstrap/BD-011/) and
    [`BD-012/`](evidence/bootstrap/BD-012/). Each bundle was written at
    [`8f30df4`](https://github.com/Dicklesworthstone/franken_waste_management/commit/8f30df4) with 21, 5 and 26
    ADR-VER-04 steps, and verifies with `shasum -a 256 -c`. The same agent re-verified them in a separate pass;
    nobody else has. `fwaste-gaterun` reruns them for a `GateRecord` once BD-028 and BD-021 exist. The first
    bundle run had refused all three passing suites: with `--nocapture`, libtest puts `test <name> ... ` before a
    test's first output line, so `bootstrap.sh` missed most step lines. It now reads each step wherever it
    starts; the minimum step counts did not change.
- **`cargo xtask` builds on the host (found by BD-010a).**
  - rch cannot intercept a cargo alias, so `cargo xtask …` compiles xtask on this Mac. `cargo run -p xtask` builds
    on Linux, then refuses to bring the binary back (`RCH-E327`). AGENTS.md had told agents to use both.
  - Running `cargo xtask check-agents-md` on 2026-12-01 therefore built xtask locally once, against the
    remote-only rule; this was noticed only afterwards.
  - The check also failed on its own terms: rch refused the commands it ran because its clone sat in macOS's
    temp directory, outside rch's canonical root. The clone now goes under `target/check-agents-md/`.
  - AGENTS.md now explains host tools and drops `cargo xtask check-allowlist` from its checked block;
    `cargo test --workspace` already runs that check on the repository through `gate_scope_01`.
  - BD-010a stays open: its check is a host tool, and running it needs a local build or `fwaste-gaterun`.
- **BD-014 in progress: the refusal registry and wording guards 490–497.**
  - `xtask::refusals` reads the plan's Appendix I (248 codes in 11 blocks) and generates two files:
    [`registries/refusals.toml`](registries/refusals.toml) and `crates/fwaste-core/src/registry.rs`.
    `cargo test -p xtask --test refusal_registry` fails while either file differs from the catalog, and prints
    the regenerated file.
  - GATE-CORE-02's structural conditions hold: every exit is between 2 and 9, every code sits in a block, and
    every guard exits 3.
  - **GATE-CORE-02's cap fails on plan v1.2.** 163 of 248 codes (65.7%) have a `human` next action, against a
    25% cap. Passing needs at least 101 more command actions, or an amended cap; that is an owner decision. The
    condition "every `cmd` action runs" waits for the verbs (BD-030).
  - `fwaste_core::wording` scans text and refuses the first guarded phrase with exit 3. The next action is the
    registry's rewrite.
  - Results on the 40-sentence M0 corpus: recall 1.000 (26 of 26), precision 0.963 (26 of 27). The one false
    positive is "The job queue was cleared before the replay.": the "cleared" rule has no context.
  - Every one of the 23 rules fires on a sentence labelled with its guard: 20 on corpus sentences, 3 on sentences
    in `wording.rs`'s unit test. A misspelt rule is caught as dead. Every registered rewrite scans clean.
  - Correction: the first version claimed "every guard is load-bearing" from a test that removed a guard's rules
    and saw recall drop. That test could not fail, since a sentence counts only when its own guard fires. It was
    replaced by the per-rule check above. Review fixes in the same change:
    - a wording refusal's cause now names the registry's guarded phrasing, where it had said "asserts a no-claim
      flag", which is wrong for 497;
    - a registry-agreement test now plants real mismatches;
    - stale doc comments were corrected.
  - The guards and the corpus were written by the same agent, so the scores are not independent evidence.
  - Still to do: the CLI, MCP and verifier legs of GATE-CORE-03, and the gate e2e scripts.
- **BD-015 closed under the bootstrap route: `fwaste-ledger`, the effect journal.** It is the first link of the
  critical path BD-015 → BD-021 (verifier) → BD-028 (gate runner) → BD-023 (e2e harness).
  - **Closing evidence:** [`evidence/bootstrap/BD-015/`](evidence/bootstrap/BD-015/) at
    [`29d4a0c`](https://github.com/Dicklesworthstone/franken_waste_management/commit/29d4a0ce556704054229c5985de33bbcb4e9d16e),
    run on worker ovh-a.
    - It ran `cargo test -j 1 --locked -p fwaste-ledger --features lab` and the e2e script under one run id.
    - Results: 5 unit, 26 gate and 2 `lab` tests pass, and the run logged 32 ADR-VER-04 steps.
    - The 10⁶-entry journal (518 MB) was written in 84 s and replayed and checked in 79 s.
    - `MANIFEST.sha256` verifies, and the planted tampered and missing-file bundles are rejected.
    - The bundle was re-checked in a separate pass by the same agent: revision, run id, step lines, manifest.
      That re-check is not independent verification.
  - **What exists**, in [`crates/fwaste-ledger/`](crates/fwaste-ledger/):
    - An append-only, hash-chained `journal.jsonl`.
    - A content-addressed payload store. Payloads are written to a temporary file, synced, renamed into place,
      and their directories synced, before any commit names them.
    - Exactly-once admission keyed by occurrence id and payload digest, following the five steps of ADR-LEDGER-06.
      A crash can be injected at each of nine boundaries.
    - Fencing leases (REF-510), torn-tail truncation, and a status lookup that checks the requester's mandate
      (REF-301).
    - Receipt verification against the journal (REF-531).
    - Retention, legal holds, garbage collection and backups that count only once they replay (REF-511, REF-530).
    - Census manifests that inclusion proofs cannot satisfy (REF-509), and semantic manifests.
    - Bitemporal records (ADR-LEDGER-05). Each commit carries its valid-time interval and a transaction time that
      never decreases: if the clock steps back, the effect is recorded at the previous record's time.
      - `journal::as_known_at(cut)` returns the journal prefix known at the cut, with its head.
      - `valid_on(day)` answers queries on both axes.
      - Readers and recovery refuse a journal whose transaction time steps back or whose valid time is empty
        (REF-531), even when every root has been re-chained.
      - A retry with the same key but a different valid time is REF-532.
    - `journal::check_airspace_debits` (INV-LEDGER-1 for airspace; REF-111). Airspace consumption with no committed
      `AirspaceDebit` for that cell is refused, with each missing placement key as evidence. One debit covers one
      consumption, so a placement listed twice is refused the second time.
    - A seeded Analog journal generator (feature `lab`).
  - **Tests added after the first BD-015 commit:**
    - **Golden journal.** `crates/fwaste-ledger/tests/fixtures/golden_journal.jsonl` was computed by a separate
      Python implementation of the record format, not by this crate. The Rust writer must reproduce it byte for
      byte. The e2e script has node recompute its hash chain as a third implementation, and a copy with one
      transaction time altered must fail.
    - **INV-P13 property test.** Generated histories whose clock steps back and forth are read at every cut. Each
      read must be the journal prefix known by then, with its head, and a later cut only adds to an earlier one.
      Planted: a re-chained journal whose transaction time steps back, and one with an empty valid time.
    - **INV-LEDGER-3 property test.** Generated runs of admissions, holds, releases, expiries, collections and
      reopenings. Checked throughout:
      - nothing but an admission changes a byte of the journal;
      - every acknowledged commitment still verifies;
      - a payload is present exactly when it was not expired;
      - a held payload is never expired.

      Planted: a deleted last commitment is caught by its receipt.
    - **Line-decoder fuzz.** A seed corpus of known defects, each applied to every golden line:
      - ten defects in the body, re-chained so that the root verifies: whitespace, duplicate key, float, exponent,
        escaped character, non-NFC text, unsorted keys, unknown field, missing field, trailing space. Each must be
        refused by the decoder's own checks;
      - six defects in the line: torn, CRLF, uppercase hex, reordered line keys, BOM, another record's root.
        None may verify.

      Then 2,048 proptest cases:
      - arbitrary bytes, bare and inside a line's framing;
      - corpus seeds with one byte replaced, none of which may verify;
      - golden bodies with one byte replaced and re-chained. Any such body the decoder accepts must re-encode to
        the same bytes, so a non-canonical body is never accepted.

      This is property-based fuzzing, not coverage-guided.
    - **Planted journals from the generator.** `fixtures/golden_journal.py` regenerates the golden byte for byte.
      It also writes two re-chained planted journals: a transaction time that steps back, and an empty valid
      time. The Rust reader and node each refuse every planted journal, for its planted reason alone.
    - **A worker commit followed by a parent crash, with real processes.** The test binary re-runs itself as a
      worker, commits, and exits holding its writer and lease, before its acknowledgement is read. On restart:
      - the parent's status query finds the commit;
      - a second worker is refused (REF-510) until the lease lapses;
      - the retry returns the dead worker's own receipt;
      - the journal holds one effect.

      Supervising the worker process itself is BD-017's.
    - **Transaction clock across a reopen and a handoff.** A writer reopened, and a new holder taking over, each
      with a clock behind the journal, record the journal's time.
    - **REF-111 test.** Three kinds of consumption are refused and listed: a placement with no entry, one debited
      to another cell, and one recorded as a custody move. Its envelope and next action
      (`fwaste airspace status`) are checked.
    - **Census metamorphic case.** Reordering a fold's tickets changes its root but never the census verdict.
    - **e2e script fix.** The JavaScript checks moved out of heredocs into `journal_chain_check.js` and
      `wire_extrema_check.js`. A defect found on the way: the wire check called `process.exit()` right after
      printing its step line. On a pipe, that cut the line short and fused it with the next one, so the
      evidence log could hold a line that is not JSON. It now sets `process.exitCode` instead.
    - **`tests/e2e/bootstrap.sh`** can now run a bead's e2e script (`BOOTSTRAP_E2E=<script>`) under the bundle's
      run id. The bead requires that run to be kept in its bundle. The script's step lines join `e2e.jsonl`, and
      a failing script fails the bundle. `tests/` joined the paths that must be committed before a run.
    - **Mutation check.** The transaction-time order check and the debit-kind filter were each disabled in one
      run. Exactly the two matching tests failed: the forged journal was accepted, and a custody move counted as a
      debit. Both were restored.
  - **A second independent review**, again a fresh-context subagent given the commit and the plan, read the
    bitemporal change.
    - It found two defects, both fixed:
      - the airspace check let one debit cover a placement listed twice;
      - REF-121 compared base years, so a real flow in 2020 prices on a real curve with a 2027 base was refused.
        Only nominal against real is checked now.
    - It found tests weaker than their names claimed, all fixed by the tests above:
      - the decoder corpus failed on the hash, never reaching the parser;
      - the e2e tamper case also changed the hash, and a crashed checker counted as a catch;
      - nothing tested the clock across a reopen;
      - the INV-P13 property test had no planted case. It now plants a re-chained step back in every
        generated history;
      - the golden's generator was not committed.
    - Not changed, and raised as owner decisions:
      - The clock clamp carries a forward clock jump into every later record.
      - The journal format changed in bd1b50a without a version bump. Journals written at 7fd9664 no longer decode,
        and are reported as REF-531, not as a schema change. No such journal exists outside test directories.
        v1 is the format of the golden.
      - A `DiscountCurve`'s level is stated by its builder; no curve registry checks it yet.
  - **GATE-LEDGER-01 evidence.** `cargo test -p fwaste-ledger --features lab` passes on a remote worker:
    - 16 gate tests and 5 unit tests at the first BD-015 commit. After the second review there are 26 gate
      tests and 5 unit tests, passing under `cargo test -p fwaste-ledger` on a remote worker. The `lab` run with
      the 10⁶ journal is recorded in the BD-015 bootstrap bundle;
    - a 10⁶-entry seeded journal that replays bitwise, with each record's payload address re-derived from the seed.
      In a debug build that took 212 s to write and 260 s to replay and check; the journal is 466 MB.
    - The JavaScript leg is `bash tests/e2e/gate-ledger-01/bd-015.sh`. It runs node's `JSON.parse` and
      `JSON.stringify` and BigInt over 2^53 ± 1 and the i128 extrema, plus a planted bare-number copy that must be
      caught. It runs on the local host, not a worker.
  - **An independent review found 11 defects and 5 test gaps. All are fixed in this change except the one noted
    at the end.** The review was a fresh-context subagent given only the code and the plan.
    - Recovery acknowledged a commit record that a crashed writer had written but never synced. Recovery and every
      reader now sync the journal first, and readers trust only the prefix they synced.
    - A torn line in `retention.jsonl` or `holds.jsonl` fused with the next append and made the ledger unreadable.
      Torn lines are now cut on open and before every append.
    - The census checked ticket ids, not contents. Two masses swapped so the total held, or a reversal repointed,
      passed. So did a fold whose published root did not match its tickets. Manifests now carry a digest of the
      full tickets, and the fold's own summary is recomputed.
    - Read-only paths created the directory they were asked to read, so a mistyped backup source "verified" as
      empty. Readers now create nothing, and a missing ledger is a usage error.
    - Backups were never synced, and could be polluted by a non-empty destination. Both are fixed.
    - Fencing tokens restarted at 1 if `lease.json` was deleted. Tokens now go above every fence the journal
      records. Garbage collection gained the "another writer appended" check that commits already had.
    - Expired payload bytes could be admitted again, and then silently collected. They are now refused (REF-511).
    - A retry with the same key but a different kind, world, cell or parents got the original receipt. It is now
      REF-532.
    - A reused CAS object was not re-synced. Two directories were never synced.
    - On the test side: syncs are now recorded by the call that performs them, so deleting one fails
      `every_acknowledgement_follows_its_syncs_in_protocol_order`. The census cases assert which check catches
      them. The property test checks that a crash commits the in-flight effect exactly when it struck after the
      record's write. The planted-loss case is caught through `verify_receipt`.
    - To check that the new tests can fail, four of the fixes were reverted in one run: the recovery sync, the
      census content check, the torn-line cut and the expired-bytes refusal. Exactly the four matching tests
      failed. The fixes were then restored.
    - Not changed: a complete but corrupt *last* line is still refused (REF-531), not truncated. It may be an
      acknowledged record, and the plan forbids silent repair.
  - **Changes to code from closed beads, made for the ledger:**
    - `Decimal::parse` (BD-011) could not read `i128::MIN`, a value the encoder writes, because it parsed the
      magnitude as an i128. The extrema test found it; a unit test now covers it.
    - A `cmd` next action may run `fwaste-verify` or `fwaste-gaterun` as well as `fwaste` (BD-011). REF-509 and
      REF-530 name the verifier.
    - `Refusal::exit()` now comes from the registry; it had been hard-coded to 3. Refusals carry bound arguments,
      so REF-533's next action is `fwaste effect status <key>` with the key filled in.
    - `RetryClass` gains `idempotent` and `never`.
    - `Money::discount` (BD-012) now takes a `DiscountCurve` (id and `PriceLevel`) instead of a bare `CurveId`.
      A nominal flow on a real curve, or the reverse, is REF-121 (OPEN-AIR-5). Before this change, mixing the two
      was not checked. The test `ref_121_nominal_flow_on_a_real_curve` checks both directions, and that the
      matching pair is admitted.
  - **Choices the owner should confirm:**
    - The CAS uses SHA-256 with domain-separated `sha256:` digests. The plan says BLAKE3, but
      `registries/scope.toml` allows only `sha2` for CAS addresses.
    - REF-539 is used for an `ExpectedState` that is no longer the head. REF-301 is used for a status lookup after
      the requester's mandate ended. REF-532 also covers a reused key with a changed intent.
  - **Not covered by BD-015's own run:**
    - The MCP and verifier legs of the wire condition need BD-030 and BD-021, and both depend on BD-015. The
      bead's bootstrap clause provides for this: BD-015 closes on its bundle; `fwaste-gaterun` reruns
      GATE-LEDGER-01 once BD-028 and BD-021 close; the BD-022 audit reopens BD-015 if that rerun fails.
    - REF-404, 411 and 446 have no test. They are decision-layer refusals: an approval with no cohort, a joint
      gain allocated as cause, a lift claimed twice. The ledger stores opaque payload bytes and computes no
      decision, so none of them can reach its inputs or outputs.

    The crash tests stop the writer but cannot drop the page cache. A power cut is not simulated; the sync-order
    trace is the only check on syncs.
  - The code, the tests and the fixes were written by the same agent. The review was a single pass by one subagent.

- **BD-021 in progress: `fwaste-verify bundle`, the offline verifier's first slice.** It is the next link of the
  critical path after BD-015. In [`crates/fwaste-verify/`](crates/fwaste-verify/):
  - `fwaste-verify bundle <dir> [--as-of <t>]` prints one `FMT-ENV-1` envelope: exit 0 with a `report` result,
    exit 8 with FWASTE-REF-530 or 531, exit 2 for a usage error, with the usage text as a `human` next action. The
    binary encodes through `Envelope::to_canonical_bytes`, which checks the contract first.
  - **It checks without trusting the writer.** It does not link `fwaste-ledger`. The journal chain, the CAS
    addresses and the receipts are re-derived from the record format. `fwaste-ledger` is a dev-dependency only,
    used to write real bundles in the tests.
    - Manifest: `shasum -a 256` lines, each a plain relative path inside the bundle, none listed twice, the
      manifest not listing itself. Every listed file must exist and match. A symbolic link or other non-regular file
      is refused.
    - A file outside the manifest is refused when the verifier reads it: the journal, receipts, retention and hold
      logs, and CAS objects. Any other unlisted file is reported as `unattested`. BD-000's RFC 3161 tokens over its
      manifest are necessarily outside it.
    - Journal, streamed: framing, the root recomputed from the body bytes, canonical JSON, journal v1's exact field
      set, `seq` equal to the position, `prior` chained from genesis, non-decreasing transaction time, a non-empty
      valid interval, no occurrence committed twice, and no torn tail.
    - Payloads: each is present at its address with the stated length, digest and canonical form, or recorded as
      expired in `retention.jsonl`.
    - Receipts (`receipts.jsonl`): each must name the key and root the journal has at its `seq`. A mismatch, or a
      receipt past the journal's end, is REF-531. Every other finding is REF-530, with up to 20 findings as evidence.
  - **GATE-LEDGER-01's verifier leg.** The wire extrema fixture (2^53 − 1, 2^53, 2^53 + 1 and the i128 extrema)
    is admitted by the real ledger, exported, and comes through the verifier byte for byte and as the same exact
    decimals.
  - **Tests** ([`tests/gate_verify_01.rs`](crates/fwaste-verify/tests/gate_verify_01.rs)): 5 unit and 6 gate
    tests pass on a remote worker (`cargo test -p fwaste-verify`).
    - A real ledger export with four effects, one expired payload and its receipts verifies. The real binary,
      run as a process, exits 0 with a checked envelope carrying the same head.
    - 18 planted defects, each applied to a fresh copy of that export, are refused with their own code and finding.
      They include a changed journal byte, with and without a new manifest; a torn tail; a changed, truncated or
      missing payload; an unlisted object; a symbolic link; a manifest path with `..`; and re-chained journals
      whose transaction time steps back, whose occurrence repeats, or whose valid time is empty. Receipts naming
      another root or a position past the journal's end are also refused. The test runs every case and reports
      every miss before failing.
    - The five committed bootstrap bundles verify. BD-000's seven files outside its manifest are reported as
      unattested: its RFC 3161 tokens and a later check's log. A copy of BD-015's bundle with one appended
      log line is refused.
    - The binary exits 2 for usage errors and 8 for a changed receipt file.
    - A property test (64 cases) changes one byte in a random file. Without a new manifest, nothing verifies;
      with one, nothing in the journal, receipts or payloads verifies.
    - **Mutation check.** Three of the planted cases are each caught by exactly one journal check: a cell name
      changed without recomputing the root (still canonical JSON), a forged `prior` on a re-hashed line, and a
      wrong `seq` on a re-chained journal. With the root, `prior` and `seq` checks deleted, exactly those three
      cases fail and no others. The renamed cell was then accepted as verified, and the other two were
      refused only as REF-531 through the receipts. The checks were restored before the passing run.
  - **A defect the tests caught.** The first remote run failed two tests: the binary printed envelopes without
    `result.kind`, which `FMT-ENV-1` requires. A unit test now checks the envelope of every outcome.
  - **For the owner:** the plan calls the verifier "std-only" and defines that as no network, subprocess or source
    checkout. A unit test pins those two properties for both source files. Its dependency closure is not literally
    std-only. It is std plus the project's `fwaste-wire` and `fwaste-core` contracts, `sha2`, `serde_json`, and
    their dependencies: 25 crates, all already in the main workspace, so nothing new enters the lockfile. A
    literal reading would need a hand-written SHA-256 and JSON reader, and would drop the NFC check.
  - **Not in this slice; BD-021 stays open:**
    - `GateRecord`s and runner attestations (REF-536): no signature crate is allowlisted, so this waits on a
      signature-scheme decision;
    - `census`, `plan check` (REF-540), `beads audit`, and REF-603 and 605;
    - the bead's e2e script.

- **BD-016 in progress: the forecast registry, register before resolve.** In
  [`crates/fwaste-ledger/src/forecast_registry.rs`](crates/fwaste-ledger/src/forecast_registry.rs):
  - **A forecast is a ledger effect.** `register` admits a `ForecastRegistration` whose payload is the canonical
    `ForecastRecord`, and `resolve` admits a `Resolution` whose parent is that registration. Exactly-once
    admission, crash recovery, backups, `fwaste-verify bundle` and as-known-at reads therefore apply unchanged.
    A forecast's id is its registration key, so the record it names is frozen. A recalibrated forecast is a
    new registration.
  - **The record** has the ADR-FCST-01 and 02 fields:
    - estimand, subject and horizon (event time);
    - the evidence cut, as a state root;
    - quantiles, categorical probabilities or a sample digest;
    - the scoring rule, the resolution source, and the declared `publication_by` delay;
    - the target vintage (first release, a named vintage or a finalization rule);
    - model, baseline, and `prospective` or labelled `backtest`.
    Malformed records are rejected before anything is written. That covers crossing quantiles, probabilities
    not summing to exactly 1, a rule that cannot score the distribution, an interval score missing its two
    quantiles, and a baseline that is the model itself. All values are exact decimals; the plan's `alpha: f64` is a
    decimal string.
  - **REF-206 (exit 3).** A prospective forecast is refused when its horizon starts on or before the day its commit
    would carry. That is the writer's commit time, not the caller's clock: once a later commit exists, a
    registration made with a clock that is behind is judged at the time it would actually be recorded. A
    resolution whose data were published before the registration is also refused. A retry of a committed
    registration returns its receipt even after the horizon has begun.
  - **OPEN-FCST-1's default is in force (REF-216, exit 4).** Every registration's witness is `LocalSequence`: its
    journal position, root and transaction time. `check_prospective_claim` allows internal use and refuses a
    public prospective claim unless the witness is anchored outside the ledger before the horizon starts. A
    backtest backs no prospective claim at all (REF-206). The anchor itself is OPEN-FCST-1, due M1, so the registry
    never produces a stronger witness on its own.
  - **Vintages.** First-release and later-vintage resolutions are separate records. `known_at(cut)` returns each
    forecast with the resolutions committed by the cut, so a later revision never reaches an earlier cut
    (GATE-DATA-02's property, here on the registry).
  - `fwaste-core` gains REF-206 and REF-216 with the registry's next actions. The writer gains `commit_time`,
    which `admit` now uses too.
  - **Tests** ([`tests/forecast_registry.rs`](crates/fwaste-ledger/tests/forecast_registry.rs), 7, passing in the
    remote `cargo test --workspace` run):
    - registration, witness, payload round trip and exactly-once retries;
    - three planted late registrations plus the clock-behind case, each refused with nothing committed;
    - an early resolution refused;
    - vintages and cuts;
    - eight malformed resolutions;
    - the witness matrix: local, operator-attested, one anchor before or at the outcome, and multi-witness;
    - 22 malformed records and three well-formed edge cases;
    - a property test (256 cases): a registration on day D is refused exactly when its horizon starts on or
      before D, and otherwise reads back unchanged.
  - **Not in this slice; BD-016 stays open:**
    - scoring and monitors (ADR-FCST-03; they landed in the next entry), and censored outcomes;
    - the `fwaste forecast` verbs, which need BD-030;
    - the bead's e2e script, which drives those verbs;
    - closure itself, which waits on BD-028, BD-021, BD-023 and BD-022.
    `register` and `resolve` scan the journal to find a record, which is linear in its length.

- **BD-016: proper scores and model monitors.** In
  [`crates/fwaste-ledger/src/forecast_score.rs`](crates/fwaste-ledger/src/forecast_score.rs):
  - **Each resolution carries its score.** `score(record, outcome)` is a pure function of the frozen record and one
    resolved outcome. `known_at` attaches it to every `ResolutionView`, so first-release and later-vintage scores
    stay separate and a revision never rewrites an earlier score. Scores are negatively oriented.
  - **The four registered rules:**
    - **CRPS** from quantiles: twice the mean quantile (pinball) score over the registered levels;
    - **Brier**: the sum of squared errors over the categories; an outcome outside the listed categories had
      probability 0;
    - **Interval score** at α: the width plus 2/α times any miss, using the α/2 and 1 − α/2 quantiles;
    - **Log score**: −ln p of the outcome; infinite when the forecast gave it probability 0.
  - **Exactness.** CRPS, Brier and the interval score use exact rational arithmetic. They are written at 18
    decimal places, half-even, and `exact` says whether rounding happened. A logarithm has no exact decimal, so
    the log score uses deterministic 18-digit integer arithmetic and is written at 12 places. It is reproducible on
    every platform and is never marked exact unless it is 0.
  - **Monitors (ADR-FCST-03).** A `Monitor` names a model, its declared baseline, a vintage, a minimum number of
    pairs and a threshold. It pairs each model forecast with the baseline's forecast for the same estimand,
    subject and horizon, and averages the exact score differences. The result is `Insufficient`, `Within` or
    `Breached`. A breach demotes the model's `Known` claims to `Estimated` (`MonitorStatus::demote`).
    Infinite and not-computable scores are left out of the pairs, so they never improve a model's standing.
  - **Tests** ([`tests/forecast_score.rs`](crates/fwaste-ledger/tests/forecast_score.rs), 7, plus a unit test for
    −ln; passing on a remote worker together with the registry suite):
    - hand-computed CRPS, interval, Brier and log scores, including a point forecast scoring 0 and an unlisted
      category;
    - −ln at nine probabilities against known values to 12 places;
    - the Brier score's strict propriety (256 generated forecast and truth pairs): the expected-score gap is
      exactly Σ(q − p)²;
    - the log score's monotonicity (256 cases);
    - an end-to-end monitor: six forecasts registered and resolved in a real ledger, read with `known_at`, and
      breached, within or insufficient by threshold, pair count and vintage. A later final vintage that favours
      the model does not reach the first-release monitor.
  - **Mutation check** (three remote runs, sources restored byte-identical each time). Six mutations:
    - CRPS without its factor 2;
    - Brier ignoring an unlisted outcome;
    - −ln without the series' factor 2;
    - the interval score without the upper miss;
    - the breach comparison reversed;
    - the monitor's vintage filter dropped.

    Each failed its targeted test. The propriety and monotonicity properties survive the scoring mutations, as
    they should: halving −ln keeps it monotone, and every outcome in the propriety test is listed. The
    hand-computed tests catch those mutations instead.
  - **Not in this slice; BD-016 stays open:**
    - the "widened interval" half of a breach (the plan does not say by how much), and the baseline models
      themselves (seasonal naive, LandGEM, survey-ratio). A monitor compares against whatever baseline forecasts
      are registered;
    - scores for sample distributions, which need the stored sample read from the CAS (`NotComputable` for
      now), and censored outcomes;
    - the `fwaste forecast score|monitor` verbs (BD-030), the e2e script and closure.

- **BD-017 in progress: `fwaste-runtime`, the sole asupersync owner.** New crate
  [`crates/fwaste-runtime`](crates/fwaste-runtime/src/lib.rs). It is the only crate that names asupersync, pinned
  `=0.7.0` with default features off and `slim-runtime-profile` plus `process` on (ADR-SUB-02). The defaults
  include `nightly-outcome-try`, and the main closure builds on stable.
  - **`Runtime`** owns one current-thread asupersync executor. Callers pass a plain `Spec` and get a plain
    `Outcome`, so no caller sees a `Cx` (ADR-SUB-04).
  - **`Runtime::supervise`** runs a pinned binary out of process, the Worker posture of ADR-SUB-01 (`fa --json`,
    `matdb-pack`, the oracles).
    - The program must be an absolute path; nothing is looked up on `PATH`. The environment is cleared to the
      variables the spec names. There is no stdin, and both output streams are drained while the child runs.
    - The child leads its own process group. The deadline comes from the runtime's timer. When it passes, the
      group is killed and the child reaped. On Linux the outcome reports whether any group member was still in
      `/proc` within 5 s.
  - **`cargo xtask check-stack-use`** (ADR-SUB-03, GATE-SUB-ADMIT-01) reports the six admission conditions. Two
    are checked from the repository:
    - one asupersync package id per closure lockfile, at the pinned version, with `fwaste-runtime` its only direct
      dependent. This is also the package-id arm of GATE-SUB-STABLE-01.
    - a non-test `asupersync::` call site that a product binary reaches.

    The other four need recorded runs, from `fwaste-gaterun` (BD-028). They are reported `unproven`, never
    `pass`, so the check exits 3 until then. Today the second condition fails as well: no product binary links
    the runtime yet. The `fwaste` CLI is BD-030.
  - The main closure's lockfile now resolves 198 packages, up from about 55: asupersync's mandatory dependencies,
    including `franken-kernel`, `franken-decision` and `franken-evidence`. None is banned by the transitive bans in
    `registries/scope.toml` (FrankenSim, `fa`, fsqlite).
  - **Tests**, passing in the remote `cargo test --workspace` run, which also built asupersync on stable:
    - [`tests/supervise.rs`](crates/fwaste-runtime/tests/supervise.rs), 5 tests with real processes:
      - exit status and both streams, including 1 MB of output drained without deadlock;
      - an environment containing only what the spec names;
      - a missing program as a spawn error, and a relative program refused;
      - a deadline that kills a shell's foreground sleep and a background grandchild holding the pipes, with the
        child, the grandchild and the group all gone from `/proc` and the test process untouched;
      - a reusable runtime after a timeout.
    - one unit test for the refused specs;
    - [`crates/xtask/tests/stack_use.rs`](crates/xtask/tests/stack_use.rs), 4 tests: this repository, plus
      planted repositories with each of the following:
      - two versions;
      - the wrong version;
      - a second direct user;
      - asupersync absent;
      - two versions in another closure's lockfile;
      - a call site only under `#[cfg(test)]`;
      - no binary;
      - a binary that does not link the runtime.
  - **Mutation check** (sources restored byte-identical each time). Six mutations, each failing its own
    assertion:
    - deadline kill aimed at the direct child only, with the group kept: "a group member outlived the kill";
    - no own process group: the deadline test fails;
    - the cleared environment dropped: the environment test fails;
    - the sole-owner rule dropped: the "second direct user" case;
    - `#[cfg(test)]` call sites counted: the "only-tests" case;
    - an unproven condition reported as passing: both the real-repository test and the planted-good test.

    One remote worker could not build the runtime at all. See the toolchain note under open owner decisions.
  - **Not in this slice; BD-017 stays open:**
    - a normal command reaching the runtime (BD-030);
    - one durable event through retry, and exact retry after a lost acknowledgement, both driven through the
      runtime (landed in slice 2, below);
    - the `LabRuntime` determinism protocol;
    - the stack-use conditions that read recorded runs;
    - closure, which waits on BD-028, BD-021, BD-023 and BD-022.

- **BD-017 slice 2: exactly-once admission driven through the runtime.**
  [`Runtime::admit`](crates/fwaste-runtime/src/admit.rs) submits one ledger `Intent`, whose occurrence id is minted
  once before the first attempt, until the ledger returns a receipt or a final error. This covers ADR-SUB-03's
  conditions "exactly one durable event through retry" and "exact retry after a lost acknowledgement that followed
  a commit" (ADR-LEDGER-02).
  - **Retry classes:**
    - `NotCommitted` (nothing reached the journal): the same writer resubmits.
    - A crash, a poisoned writer, or FWASTE-REF-533 (the commit may or may not be durable): the writer is
      dropped and reopened, which recovers the journal, and the same intent is resubmitted. The ledger's identity
      rule returns a durable commit as its own receipt and commits a lost one now.
    - Anything else, such as a refusal by rule, a malformed intent, a hold or the ledger's own I/O: final, never
      retried.
  - Between attempts the runtime waits on its own timer and honours cancellation. When the attempts run out, the
    outcome is unknown (`AdmitError::Exhausted`, exit 9), and `journal::status` answers it.
  - A `LedgerSession` opens writers lazily through a caller's closure and counts them, so a test can arm a fault on
    each writer the session opens.
  - **Tests**, [`tests/admit.rs`](crates/fwaste-runtime/tests/admit.rs), 5 tests, each reading the journal back:
    - a lost acknowledgement after commit, retried to the receipt `journal::status` reports, with one record;
    - each of the ledger's 13 failpoints (the 9 crash boundaries, disk full, rename, payload sync, commit sync)
      ending in exactly one durable event. The three definite failures keep their writer; the other ten replace
      it;
    - three successive writers failing (a torn commit, a crash before commit, a lost acknowledgement) and one
      event, after three waits on the runtime's timer;
    - a reused id with a changed payload (FWASTE-REF-532) and a malformed intent, each tried once;
    - attempts running out as an unknown outcome that `status` then resolves to the committed receipt.

    The full remote gate passed: workspace clippy, and `cargo test --workspace` with 219 tests passed and 0
    failed. That gate ran on the tree that also carried BD-020's first slice, committed next.
  - **Mutation check**, one mutation per run, sources restored byte-identical. Each failed its own test:
    - FWASTE-REF-533 treated as final: the commit-sync-failure case fails;
    - a lost writer kept, not reopened: four of the five tests fail;
    - no wait between attempts: the timer assertion fails;
    - refusals retried: the refusal test fails;
    - a definite pre-commit failure reopening the writer: the per-fault writer-count assertion fails. That
      assertion was tightened before the mutation runs, because the first version accepted either behaviour.
  - `cargo xtask check-stack-use` still reports conditions 3 and 5 as `unproven`. They pass only from a recorded
    run (BD-028), and the details now name the tests that would produce one.

- **BD-020 in progress: `fwaste-sealer`, the sealed side of the gym.** New crate
  [`crates/fwaste-sealer`](crates/fwaste-sealer/src/lib.rs), with its own binary `fwaste-sealer`. It is meant to
  run under its own OS user, which the agent account cannot read (ADR-GYM-04, GATE-SEAL-01).
  - **The sealed store** ([`store.rs`](crates/fwaste-sealer/src/store.rs)):
    - a directory of mode 0700 holding a 32-byte evaluator key from `/dev/urandom` (mode 0600) and an
      append-only draw log;
    - a store any other account could read (the directory, the key or the log) is refused, never used (exit 8);
    - from an account that cannot read the store, opening it is refused with FWASTE-REF-604 (exit 7, next action
      `fwaste robot-docs gym seal`). The refusal's cause is the same whatever was asked for.
  - **Seed blocks** ([`seeds.rs`](crates/fwaste-sealer/src/seeds.rs)):
    - The sealer draws a block when a committed request (`sha256:` digest) arrives; the agent never picks it.
    - A retry of the same request gets the same block. The same request under another family is a conflict.
    - Indices within a principal family run 0, 1, 2, … and are never reused (§42.6).
    - A block's seed is HMAC-SHA-256 of the key over the family and index, so blocks are independent. A draw is
      keyed by `StreamKey { source, entity, t, episode }` and never depends on call order (review E34).
    - Each receipt carries a commitment to its seed. The seed itself never leaves the sealer process, and
      `Debug` on a seed prints only the commitment.
  - **Positive replay:** `SealedStore::replay` re-derives a block's seed from the key and checks it against the
    commitment recorded at draw time. Every load checks every recorded block that way, so the sealer refuses to
    draw (`Corrupt`, exit 8) under another key, or from a log with an index out of order or a request drawn
    twice. A torn final append, never acknowledged, is cut off.
  - **The denied-read witness** ([`witness.rs`](crates/fwaste-sealer/src/witness.rs)), run from the agent
    account. It lists the store and opens the key, the log and an item that cannot exist. The store is sealed
    only if it is visible (a control) and every attempt is denied alike, so an existing item and an absent one
    leave equal traces. `fwaste-sealer witness` exits 0 when sealed and 8 when not.
  - `fwaste-core` gains FWASTE-REF-604 (retry class `never`) and `TxTime::to_rfc3339`, the wire's `as_of` form,
    for the binary's refusal envelopes.
  - **Tests**, all passing remotely:
    - 4 unit tests: RFC 4231 HMAC vectors 1, 2 and 6; length prefixes; block and draw independence across
      every key field; name checks.
    - [`tests/seal.rs`](crates/fwaste-sealer/tests/seal.rs), 6 tests:
      - indices per family, retries and conflicts;
      - replay after reopening, with draws in reverse order equal to the originals;
      - a changed key, a short key, an out-of-order log, a repeated block, and a torn tail;
      - modes 0750, 0640 and 0604 refused;
      - another account denied every read alike and refused with 604 (exit 7, checked envelope), with
        replays of an existing and a missing block refused identically and nothing written;
      - the binary's verbs and usage errors.
    - 2 `fwaste-core` tests: `to_rfc3339` against fixed instants, and a property test that every second in years
      1–9999 round-trips through `TxTime::parse`.

    The other account is real on 8 of the 19 build workers, whose build account is root: the test runs the binary
    as `nobody` through `setpriv`. On the others the test takes every permission off the store, so the kernel denies
    the owner the way mode 0700 denies everyone else. Both ran clean, on vmi1152480 (root) and ts1 (`ubuntu`). The
    workspace gate passed with 219 tests, 0 failed. The reachability control was added after that run, and the
    sealer suite passed again on both kinds of worker.
  - **Mutation check**, one mutation per run, sources restored byte-identical. Each failed its own test:
    - the witness ignoring its reachability control;
    - only a world-readable store counted as exposed;
    - a retry drawing a fresh block;
    - indices shared across families;
    - recorded commitments left unchecked;
    - a denied read reported as I/O rather than 604. This ran on a root worker, through `setpriv`;
    - a torn tail left in place.
  - **Not in this slice; BD-020 stays open:**
    - the sealed truth (`TruthParcel`, INV-STREAM-2) and the mark tables;
    - opening a world from a block (`fwaste world open --seed-block`);
    - the sealer's OS user, an install step. The witness from the deployed agent account is its evidence;
    - GATE-SEAL-01 recorded under `fwaste-gaterun` (BD-028) and closure.

- **Test scratch directories are removed when dropped (AGENTS.md).** The ledger, verifier and forecast-registry
  suites created a fresh directory under `CARGO_TARGET_TMPDIR` for every case and never removed it. On a worker
  that directory sits inside the synced project, so each run left about 256 ledgers and 80 bundles behind. Each
  suite's `fresh()` now returns a guard that removes its directory when dropped, on failure as well as success.
  The lab suite's million-entry journal, about 500 MB, is removed the same way; before, it was removed only when
  the test passed.
  - The verifier's property test now exports a fresh ledger for each case instead of sharing one static
    bundle, which was never dropped.
  - Clippy, including the `lab` feature, and `cargo test --workspace` pass on remote workers. The lab suite was
    compiled but not run.

- **BD-013 in progress: the claim model, and GATE-CLAIM-01's check.** BD-040, BD-084a and BD-155 build on it. In
  [`crates/fwaste-core/src/claim.rs`](crates/fwaste-core/src/claim.rs):
  - **A `ClaimRecord` cannot be built or decoded without an evidence class and a basis.** Either omission is
    refused with REF-210, from Rust or from JSON. The value is read only through `reading()`, which returns it
    with its basis, evidence class and knowledge state (INV-CLAIM-1). Claims are immutable and carry:
    - a typed measurand in one of four families: world, contract, counterfactual or authority;
    - their observation lineage and ancestry, a verification level, and a half-open valid time;
    - one of the 11 evidence classes of ADR-CLAIM-02;
    - five orthogonal knowledge dimensions, so a value can be stale, conflicted and redacted at once.
  - **Rules, each with its registered exit and next action:**
    - REF-201: an `Estimated` value used where only `Known` is admitted.
    - REF-213: statistical or structural members intersected, or members under different assumption sets.
    - REF-214: independence assumed between claims that share an observation event, a common-mode error or a
      calibration, including one inherited through a derived claim's ancestry.
    - REF-217: an absent row read as censored without A3 applicability evidence, or read as zero at all.
    - REF-230: a point asked of a set. The refusal returns the set; a request for one member by method is
      exempt.
    - REF-232: back-cast history cited as measured, also when a derived wrapper hides it.
    - REF-705: Shadow data, or a claim derived from it, offered to the twin store.
    - REF-904: a point asked of a contradiction, with every member shown.
    - REF-907: a joined-site error scale moved to an unjoined or sub-threshold site without a coverage indicator
      and a widened prior (INV-CLAIM-3).
  - **Quantity sets** have two or more members, one per method. Each member is a claim with its own evidence
    class, knowledge state and set semantics.
    - Intersection is computed only for jointly valid restrictions under one assumption set, and only on a
      common basis and unit. It is exact, and an empty result is a contradiction.
    - A union is the hull.
    - A combined interval is itself a derived claim: stale if any member is stale, and its estimation the weakest
      of its members'.
  - **INV-CLAIM-2.** A claim that is synthetic, or has a synthetic ancestor, never enters the twin or Shadow
    store. A twin claim enters a Sim world only through `relabel_for_sim`, which makes it a synthetic claim
    naming the original.
  - **OPEN-CLAIM-1's default is in force.** An elicited claim or set member is not allowed.
  - Nothing in a claim crosses the wire as a JSON number. Year bases became strings (`fiscal-09`), and
    `BasisVector` gained its wire form.
- **GATE-CLAIM-01's check.** [`fwaste_wire::claimcheck`](crates/fwaste-wire/src/claimcheck.rs) reads an
  envelope's result. It finds bare numbers, exact quantities outside a claim, and claims missing a basis, an
  evidence class or any of the five knowledge dimensions. `xtask check-envelopes PATH...` runs it over `.json`
  and `.jsonl` envelope files: exit 0 when clean, 3 on violations, and 5 when it finds nothing, because checking
  nothing is never a pass. The KA corpus it is meant to run over arrives with BD-024. Until then the gate runs
  over the envelopes the claim model emits.
- **Tests** (remote `cargo test --workspace`, all passing):
  - [`fwaste-core/tests/claim.rs`](crates/fwaste-core/tests/claim.rs), 19 tests:
    - one test per refusal, each checking its exit, its code in a checked `FMT-ENV-1` envelope, and a
      next action that can be run;
    - all 64 transfer cases;
    - constructor edge cases.
    - Property tests, each with a planted violation:
      - INV-CLAIM-1 (256 cases): byte-identical round trips with no JSON number, and a dropped evidence class or
        basis refused;
      - INV-CLAIM-2: generated worlds and ancestries;
      - exact intersection and union.
  - [`xtask/tests/gate_claim_01.rs`](crates/xtask/tests/gate_claim_01.rs), 3 tests:
    - The claim model's 12 envelopes pass, through the library and through the real binary: a value, a set, a
      refused point read, and nine refusals.
    - Nine planted violations are each named, and the binary exits 3. A file that is not `FMT-ENV-1` is a
      violation.
    - An empty directory, a missing path and no arguments exit 5, 5 and 2.
  - Two `claimcheck` unit tests.
  - **Mutation check.** Three checks were deleted at once, then restored byte for byte: synthetic ancestry in
    `admit`, shared calibrations in `assume_independent`, and numeric strings in `claimcheck`. Exactly five
    tests failed, each the one aimed at its check, and nothing else did. The INV-CLAIM-2 property test shrank to a
    Shadow-world claim with one synthetic ancestor.
- **Not in this slice; BD-013 stays open:**
  - INV-PHYS-1, with REF-811 and REF-801;
  - golden envelope files, fuzzing, and the bead's e2e script;
  - the `fwaste claim` verbs, which wait on BD-030;
  - closure, which waits on BD-028, BD-021, BD-023 and BD-022.

## Closed workstreams

BD-000 (`fw-94u.1`), BD-010 (`fw-ddb.3`), BD-011 (`fw-ddb.4`), BD-012 (`fw-ddb.5`), BD-015 (`fw-ddb.8`) and
BD-021 (`fw-zjh.3`, bundle `evidence/bootstrap/BD-021/` at f9f8356) and BD-030 (`fw-rew.1`, bundle
`evidence/bootstrap/BD-030/` at 92b23b5) are closed under the bootstrap route (above). No epic is closed. The open workstreams are the
work-package epics in
[`.beads/issues.jsonl`](.beads/issues.jsonl):

| Epic | br id | Scope |
|---|---|---|
| WP-01 | `fw-ddb` | Spine: wire, core, ledger, runtime |
| WP-02 | `fw-zjh` | Sealer, verifier, KA register |
| WP-03 | `fw-rew` | Agent surface |
| WP-04 | `fw-94u` | Mirror and ingest |
| WP-05 | `fw-2an` | Twin cards TX/CA and F3 |
| WP-06 | `fw-78b` | Stream and custody |
| WP-07 | `fw-icm` | Collection: accounts to labour |
| WP-08 | `fw-4pa` | Disposal: cells to obligations |
| WP-09 | `fw-xzi` | Transfer, MRF, scrap, organics |
| WP-10 | `fw-kbq` | Gym |
| WP-11 | `fw-jjw` | Agency and decisions |
| WP-12 | `fw-05n` | Markets, wall, municipal |
| WP-13 | `fw-v91` | FrankenSim and wastedb |
| WP-14 | `fw-fjk` | Field connectors and Shadow |
| WP-15 | `fw-b2k` | National twin, Canada, remote |
| WP-16 | `fw-zde` | Capital and cockpit |
| WP-17 | `fw-had` | Accounting fold and FA bridge |
| WP-18 | `fw-h0p` | Operator-data feasibility: consent, consented sample, JoinReport |
| WP-19 | `fw-xp2` | Part IX first slices |

## Open owner decisions

- BD-087 (GATE-CLOSE-01) and BD-122 (GATE-WALL-01) must pass by M1 under the §55.3 deadline rule, although their
  register milestone is M1.5.
- GATE-TWIN-03's M2 scoring arm is a `review` entry and never blocks a milestone.
- BD-099b (`wasm-v1`) shares WP-10's existing M2 staff-weeks.
- Three choices made in bead review need confirmation:
  - BD-136 closes on the KILL-WEDGE-DATA record when no sample exists;
  - BD-051 authors GATE-MAT-01's three candidate cards;
  - the OR-WST-07/08 timing convention in Appendix K.6.
- Three allocations do not match the schedule:
  - WP-03 has no M1–M1.5 time for BD-034 and BD-035;
  - WP-11 has 2 staff-weeks at M2 but nothing due after M1.5;
  - WP-15 has 2 staff-weeks at M3 but nothing due at M3.
- Raised during implementation:
  - GATE-CORE-02's 25% cap on `human` next actions fails on plan v1.2 (66%). Either about 101 more command
    actions are needed, or the cap must be amended (BD-014).
  - The CAS digest is SHA-256, as `registries/scope.toml` allows, where the plan says BLAKE3 (BD-015). The
    sealer's seed blocks use HMAC-SHA-256 for the same reason (BD-020).
  - The sealer's evaluator key is 32 bytes from `/dev/urandom`, stored in a file of mode 0600. The plan does not
    say how the key is kept, rotated or backed up. Losing it makes every drawn block unreplayable (BD-020).
  - Refusal codes chosen for cases the catalog does not name: REF-539 for a stale `ExpectedState`, REF-301 for a
    status lookup after the mandate ended, and REF-532 for a reused key with a changed intent (BD-015).
  - The journal's transaction clock never steps back: an effect admitted while the clock is behind is recorded at
    the previous record's time. One forward clock jump is then carried into every later record until the clock
    catches up. The plan has no rule for this. Refusing a large step instead would block admission after one bad
    jump (BD-015).
  - `fwaste-verify` is "std-only" in the plan, defined as no network, subprocess or source checkout. Those two
    properties are tested. Its dependency closure is std plus `fwaste-wire`, `fwaste-core`, `sha2` and
    `serde_json`: 25 crates, none new to the workspace. A literal std-only build needs a hand-written SHA-256 and
    JSON reader, and loses the NFC check (BD-021).
  - Runner attestations and `GateRecord`s (REF-536) need a signature scheme, and no signature crate is allowlisted
    in `registries/scope.toml` (BD-021).
  - BD-015's test list includes REF-121 (a nominal flow discounted at a real rate). That is a money check, not a
    ledger one. It is now enforced in `fwaste-core` (BD-012), where discounting happens.
  - INV-CLAIM-2 has no refusal code for a synthetic claim offered to the twin or Shadow store, so it is typed
    invalid input. The Shadow-to-twin case uses REF-705, which the catalog names for it (BD-013).
  - GATE-CLAIM-01's "bare number" is read as follows. In a `robust`, `indeterminate`, `value` or `set` result, a
    JSON number or a numeric string outside an exact quantity is bare; an id made only of digits would trip it.
    Integers in `report` and `job` results describe the tool's own run, such as files checked, so they are not
    checked (BD-013).
  - REF-201's "`Estimated` ceiling" is read as a consumer that admits only `Known` values. REF-213's next action
    names `--rule union`, the combination that is always legal (BD-013).
  - "CRPS for continuous" forecasts is computed from the registered quantiles as twice the mean quantile score.
    That is the usual quantile approximation; an exact CRPS needs a distribution family the registry does not
    record. The log score is written at 12 decimal places, because a logarithm has no exact decimal (BD-016).
  - ADR-FCST-03 demotes a breached model's claims to `Estimated` "with a widened interval" but gives no widening
    rule. Demotion is implemented; widening waits for a rule (BD-016).
  - asupersync 0.7.0 needs rustc 1.95 or later: every `sysinfo` 0.40 release, which it requires, declares
    rust-version 1.95. `rust-toolchain.toml` names only `stable`, so a build worker whose installed stable is
    older cannot build the main closure. One remote worker had 1.93.1. Pinning an exact toolchain belongs to
    ADR-SUB-06's qualification matrix (BD-009). Until then, GATE-SUB-STABLE-01 holds on a current stable only
    (BD-017).

## Representative commits

- [`93efa99`](https://github.com/Dicklesworthstone/franken_waste_management/commit/93efa99c8476b864c12265b27ff4f078813a2590)
  Import FrankenWaste plan v1.2, evidence record, reviews and bead graph.
- [`960e25d`](https://github.com/Dicklesworthstone/franken_waste_management/commit/960e25d4a481e7daa09cdb2b1bab817a5b9712fe)
  Bead review round 4: per-arm gates, dependency gaps, scoped tests.

- [`0aeabbd`](https://github.com/Dicklesworthstone/franken_waste_management/commit/0aeabbd)
  Rust workspace: xtask allowlist and AGENTS.md checks, fwaste-wire, fwaste-core.
- [`05c13a6`](https://github.com/Dicklesworthstone/franken_waste_management/commit/05c13a6)
  BD-010, BD-011, BD-012 bootstrap evidence bundles.

## Notes for agents

- **Start here:** [`README.md`](README.md), then plan §0.1, then `br ready --json`. The first ready beads are
  BD-000 (day-1 capture), BD-010 (allowlists), BD-136a (operator-data consent request) and BD-152 (the
  franken_accounting ask set).
- **The plan governs and is assembled.** Edit `planning/plan_parts/`, rebuild it with
  `planning/plan_tools/assemble.py`, then recompile the beads with `gen.py`, `coverage.py` and `sync.py`. Never
  hand-edit a bead: the next sync overwrites it.
- **Do not rerun** `planning/plan_tools/editNN.py` or `planning/beads_gen/patchNN.py`. They were one-time edits
  and their assertions fail on the current files.
- **Known answers are immutable** (ADR-VER-06). A correction is a new revision, for example KA-WST-05 rev 4.
