# FrankenWaste — Audited Multi-Mode Analysis (run 20261130T2200Z)

## Bottom Line

**What the audit supports.** Two bounded reasoning passes were run and then audited by an independent auditor. They
support three program-shaping conclusions:

1. **Value: the gym must price airspace by remaining life and regime, never by a constant.** The value of a cubic
   yard of landfill airspace saved today depends on remaining life T, the discount rate and the binding constraint.
   It does not depend on a single $/cy figure.
   - At r 5–8% and g 0–2%, DR1's undiscounted $32/cy overstates PV by 1.3–2.2× at T = 10 yr and 3.0–18.6× at
     T = 38 yr (C001).
   - The sign of DR1's own special-waste example is undetermined: break-even life is 10.4–24.8 yr (C002).
2. **Twin: build capacity from components, treat density as a site latent, and never transfer error to unjoined
   sites.** Free federal data identify annual disposal well and remaining capacity only as a wide interval.
   - GHGRP tonnage agrees with TCEQ at a median of 0.992 (C017).
   - Remaining capacity agrees at a median of 1.015, but the IQR is 0.71–1.29 and p90 is 1.73 (C014). The scatter
     grows as sites fill (C016).
   - The canonical ingest trap is real: the GHGRP "history" table holds only pre-reporting years. A literal
     implementation overstates remaining capacity by ~26% at the median (C013).
   - A fixed 1,200 lb/cy density adds a +20% bias (C019).
   - All of these error estimates come from large, scaled, joined sites and do not transfer (C021).
3. **Wedge: robust levers rank only as tiers, and no improvement fraction is measured yet.** In P01's model, three
   FL-1 levers form a robust top tier: pricing with churn geography, revenue assurance and route-day removal (C005,
   HYPOTHESIS). But the decision-attributable improvement fraction dominates most rows (C008), and none is measured
   anywhere. North-star metrics must therefore be *measured* improvement fractions, and the gym must score cash and
   stock, never per-lever weights.
   - At RNG sites, D3 attribute value is first-order and policy-clocked: $21–31/MMBtu gross at $1.61–2.40/RIN
     (C004, VERIFIED).

### Recommended posture

Adopt the corrections above in the plan's twin, gym and value sections. ADJ-12/13/14/20/28 have done this; see
`planning/brenner/analyses/ADJ_lead.md`.

Do not let any per-lever dollar figure in the plan read as a forecast. They are model-conditional orderings.

### Confidence basis

- **High** for C013, C014, C017, C018, C019 and C021. They were reproduced from public bytes. The auditor re-ran both
  reproductions byte-identically and matched all 24 file hashes.
- **Moderate** for the corrected deductive claims (C001, C002, C006, C007).
- **Low-to-moderate** for model-conditional orderings (C005, C009).
- Confidence does not come from the number of passes. The two passes used different methods (Fermi Monte Carlo;
  statistical reproduction) on different questions.

## Decision Contract

- **Primary question (Q-001).** What design for FrankenWaste lets AI agents run a waste company end to end so that
  it makes the most money over the long term without cheating physics, law or the future?
- **Subquestions run here:**
  - PU-1: where the money is;
  - PU-2: what free public data can identify per landfill.
- **Decision owner.** The repository owner; the lead operator acts for them in planning.
- **Horizon.** Plan M0–M4 (24 months); the values discussed run over landfill lifetimes.
- **Loss function** (MOR_CASE Part 0):
  1. A gym whose winner is a liquidation policy.
  2. A twin that presents an interval as a site fact.
  3. A wedge that cannot deliver.

## Verified Material Findings and Decision Inputs

### C013 — GHGRP history table holds only pre-reporting years (VERIFIED)

- **Correct construction.** Cumulative disposal = hist (pre-reporting years) ∪ annual (2010..Y), deduplicated per
  facility-year. Both tables repeat the facility-year total on every method row: 344 and 29 duplicate keys.
- **Impact of the trap.** Hist-only gives a TX median GHGRP/state remaining ratio of 1.26 (p90 3.72), against 1.01
  with the union.
- **Plan effect.** Ingest refuses hist-only (FWASTE-REF-260). MOR_CASE E202 is corrected and E609 is added.

### C014 / C017 / C018 — What GHGRP identifies for large TX sites (VERIFIED)

TX, n = 54, grade A/B joins, as of 2024-08-31:

| Quantity | Median | IQR | Tail | Effect |
|---|---|---|---|---|
| Remaining capacity | 1.015 | 0.71–1.29 | p90 1.73 | Admissible set ≈ [0.58G, 2.3G] at 80% for sites ≥ 30% remaining |
| Annual tons | 0.992 | 0.915–1.139 | — | A-grade for GHGRP sites |
| Remaining life | −0.7 yr | −6.0 to +3.7 yr | \|Δ\| p90 63 yr | Life is always an interval with tails |

### C019 — Density is a site latent (VERIFIED)

TX reported rates across 151 Type I/IAE landfills run p10 675 to p90 1,661 lb/cy. A fixed 1,200 lb/cy biases
remaining capacity by +20%.

Effect: FWASTE-REF-110 refuses a fixed-density conversion presented as a site fact.

### C021 — Error estimates are sample-conditional (VERIFIED)

- Joined sites are large: median 298,644 st, against 9,039 st for unjoined permits.
- They are scaled (53 of 54).
- State data carry their own gross errors.

Effect: joined-site error is never applied to unjoined or sub-threshold sites as observed. Those sites carry a wider
prior and a coverage indicator.

### C004 — RNG attribute value is first-order and policy-clocked (VERIFIED)

- LMOP: 433,700 GGE/yr per Mt of MSW ≈ 642k D3 RINs/yr. The 77,000 Btu LHV/RIN figure is confirmed at
  40 CFR 80.1415(b)(5).
- At $1.61–2.40/RIN that is $21–31/MMBtu gross.
- CWCs are unavailable for 2026–27 absent EPA action (E604).
- The D3 price level rests on secondary sources.

Effect: attribute prices are exogenous sealed tapes shared across paired seeds (IW-11).

### C010 — E134 is not a fleet anchor (VERIFIED)

The literal reading implies ~$2.8M collection revenue per vehicle-year. WM reports ~18,900 core collection vehicles
(secondary summary).

### Partially supported findings that shape the plan (corrected statements govern)

- **C001: discounting dominates airspace value.**
  - T is the largest single driver, but m (end-of-life contribution) is a material second driver.
  - Model p10–p90 V_cy: $3.2–14.9 (FL-1), $3.6–17.8 (FL-2), $2.5–7.1 (FL-6), on illustrative inputs.
- **C002: E124's sign is undetermined.** T* = 10.4–24.8 yr. Note the r = 5%, g = 2% corner, which P01's grid
  skipped.
- **C006: FL-2 expansion PV is endowment, not decision delta.**
  - L14's p50 is $54M, a ~$3.9M/yr annuity, about equal to the summed operating levers.
  - The gym scores expansion *decisions* against a sealed permit-state family and never credits the endowment.
- **C007: FL-6 airspace value concentrates in short-life sites.** p10–p90 33–74% of PV sits on 8–20% of use.
  Portfolio-average V_cy misleads.
- **C008: improvement fractions dominate 15–19 of 26 rows.** Effect: no per-lever weights.
- **C009: the value–measurability inversion holds for FL-2 only.** It is near zero for FL-1 and FL-6, with wide
  intervals. Integrated operators have levers that are both high-value and shadow-measurable.
- **C015: CA replicates TX.** But grade-A joins show ~+11% central bias (1.06–1.27). The measurement model needs a
  state × source × join-grade bias term.
- **C016: scatter grows as sites fill.** The TX "envelope ratio" is a rescaling, not separate evidence. Capacity
  error and cumulative error are not separately identified from GHGRP plus state remaining alone.
- **C020: joins limit coverage.**
  - Grade A requires the same FRS ID or a crosswalk.
  - Point-distance rules on 2-dp coordinates fail; polygons are needed.
  - Even grade A can be wrong (the McCarty Road chain).
- **C022: rescission exposure.**
  - Per-site *capacity* loses its only free source for ≥ 12.1% of 2023 HH disposal (PA, IN, OR, WA), ~17.8% if
    Florida's one-off study is excluded, and up to ~41.6% if unchecked states publish nothing.
  - Tonnage exposure is lower (IN quarterly, PA Power BI).
- **C024: owner identification is ~81% at brand/entity level**, not 72%. A dated subsidiary → parent alias table is
  required.
- **C003: Republic book data are consistent with E125 within ~1.35×.** The "most depletable base is future spend"
  decomposition stays HYPOTHESIS.
- **C012: safety/claims cost is pivotal at the tier boundary and unsized.** It is sized from 10-K self-insurance
  lines and FMCSA records before M1 (OPEN-LABOR-4).

## Conditions and Pivotal Unknowns

| Unknown | Why pivotal | Cheapest resolver |
|---|---|---|
| Measured improvement fractions (route-day removal, collectible leakage, churn route removal) | They dominate the lever ranking (C008) | IW-04 ticket-month quickstart; an operator holdout |
| Per-site binding regime (life vs daily/annual cap) and T | Sets λ regime and the E124 sign (C002) | Permit documents; state annual reports |
| Separate identification of capacity vs cumulative error | DecisionGrade capacity (C016, C025) | A third source: state cumulative, DEM differencing, permit documents |
| Envelope-change hazard | Rescission-era drift (C023) | Weekly SWIS snapshot diffs over 26 weeks (IW-02) |
| Expansion approval probabilities | FL-2 option value (C006) | State permit-docket outcome history |
| Safety/claims share of revenue | Wedge membership (C012) | 10-K self-insurance; FMCSA crash records |

## Recommended Actions and Experiments

These follow directly from audited claims. The plan's ADJ rulings implement them as design decisions. None is a
measured result.

- **R001. Twin construction (C013, C016, C019, C020, C021).**
  - Union-dedup GHGRP cumulative.
  - Build remaining capacity from C(t) and W(t) separately.
  - Treat density as a site latent.
  - Grade A needs the same FRS ID or a crosswalk.
  - Never transfer joined-site error.
  - Acceptance: GATE-TWIN-01 (amended) and GATE-TWIN-04.
- **R002. Gym airspace marks (C001, C002, C007, C011).**
  - Use a per-site sealed PV schedule by (T, r, g, regime).
  - Use a regime-conditioned exploit test whose long-life arm is ≥ 30 yr.
  - Acceptance: GATE-GYM-MARK with paired honest policies and an exact continuation (ADJ-14).
- **R003. North-star metrics (C005, C008, C009).**
  - Use measured, cash-converted, holdout-scored improvement fractions.
  - Use a lift ledger that counts each dollar once (IW-01).
- **R004. Rescission plan (C022, C023).**
  - Freeze HH 2010–2023.
  - Acquire state capacity sources in order PA, IN, CO, AZ, TN, OR, KY.
  - Monitor envelope events (IW-02).
- **R005. RNG attribute tapes (C004).** D3/CWC/45Z/LCFS paths are sealed, exogenous and shared across paired seeds.

## Rejected Tempting Claims

- **"A constant $/cy (book or DR1) airspace mark is good enough for the gym."** Rejected by C001 and C002. Book value
  as λ *identity* is killed in ADJ-12. A per-ton λ/ρ_stream is admissible.
- **"GHGRP history gives cumulative waste in place."** Rejected by C013.
- **"FL-1 lever ranking is robust to the point."** Rejected by C005 (corrected): only the tiers hold, and L10 is
  boundary.

## Tail Hypotheses Worth Bounded Investigation

- **C025: the hierarchical measurement model** (HYPOTHESIS).
  - Promote when held-out-state (MI, NC or GA) 80% interval coverage is 0.75–0.85.
  - Retire if it fails.
  - The plain ratio band is the M0 alternative.
- **C023: envelope staleness dominates rescission drift** (HYPOTHESIS). Test with 26 weeks of SWIS snapshot diffs.
- **C011: gym scoring design** (HYPOTHESIS). Test with PX-WST-40 (the two-period Bellman oracle) and GATE-GYM-MARK.

## Evidence and Provenance

- **Evidence index:** `MOR_CASE.md`, E001–E616. E202 is corrected; E601–E616 were added this run.
- **Canonical claims:** `MOR_CLAIMS.jsonl`, C001–C025, all audited. The ledger holds:
  - 8 VERIFIED;
  - 13 PARTIALLY_SUPPORTED;
  - 4 HYPOTHESIS;
  - 0 REJECTED.
- **Passes:**
  - `P01-FQ-value-levers` (Fermi/quantitative; MATERIAL_INCREMENT);
  - `P02-SB-landfill-identification` (statistical/Bayesian with reproduction; MATERIAL_INCREMENT).
- **Audit:** `AUD01-fresh-claude`, an independent fresh context: `.mor/run-20261130T2200Z/audit/AUD01.jsonl`.
  The auditor re-ran both reproductions and used 6 web checks.
- **Known vs novel:** 16 claims NOVEL, 8 ELABORATED_KNOWN, 1 UNASSESSED (the C012 question).
- **Cross-family check.** The Brenner passes and the Codex cross-exam (X1) are a separate design-review lane, not
  MOR evidence. Where they touch the same proposition, they agree with the audited claims: X1-01 on F3 and the
  GHGRP tables; X1-11 on envelope events.

## Limits of This Analysis

- Only two pivotal unknowns (PU-1, PU-2) were run as MOR passes. The others (PU-3..PU-9) were addressed by the
  Brenner design passes and X1, which are not audited claims.
- Lever values use illustrative inputs. They order work; they do not forecast any company.
- Identification statistics cover two states (TX, CA) and large GHGRP reporters only.
- No operator data were available. Every operator-side conclusion is a design for a test.
