RESULT_STATUS: MATERIAL_INCREMENT

# P01-FQ-value-levers — Fermi / Quantitative (PU-1)

Run 20261130T2200Z. Pass date 2026-11-30. Generation pass; it did not read any other raw output or `planning/brenner/analyses/`.

## WHAT I CHECKED

**Files read**
- `MOR_CASE.md`, in full.
- `deep-research-results-chatgpt.md` (DR1), lines 1–718, in four ranges.
- `deep_research_prompt.md` (DRP), in full.
- `planning/research/R3_public_data_sources_landfills_us_canada.md`: §2.6–§2.12 (lines 160–299) and §6–§7 (lines 400–436).

**Reproduction** (`.mor/run-20261130T2200Z/repro/P01-FQ-value-levers/`)
- `fermi_levers.py`: pure stdlib, fixed seed 20261130, 20,000 draws. Run with `python3 -I fermi_levers.py .`
  - Each input has a stated range: log-uniform, or uniform for shares and rates.
  - Base inputs for an archetype are drawn once per draw and shared by all of that archetype's levers.
  - The "dominant inputs" are found by one-at-a-time swings: each input is set to its low and then its high end,
    with the others at their midpoints.
- Outputs:
  - `lever_table.csv`: p10, p50 and p90 per lever, the central value, and the top-3 swing inputs.
  - `rank_robustness.csv`: P(lever is the top lever), P(top 3), side sums, and a value-versus-measurability Spearman
    coefficient.
  - `airspace_pv.csv`, `e124_signflip.csv`, `derived_anchors.txt`, and `run_stdout.txt`.

**Web checks** (10 calls, all accessed 2026-11-30; no personal data sent)

| # | URL or query | Result |
|---|---|---|
| W1 | https://www.epa.gov/lmop/basic-information-about-landfill-gas | Only "roughly 50 percent methane"; no rule of thumb. |
| W2 | search: LMOP "432,000 cubic feet" … | Pointed to the EPA LMOP overview deck. |
| W3 | https://www.epa.gov/system/files/documents/2022-05/overview_lmop_lfg_us.pdf | Text extracted locally from slide 4 (quoted after this table). Copy in `$TMPDIR/fwaste_mor/P01-FQ-value-levers/data/`, sha256 `d374e3db…ac527`. |
| W4 | https://www.epa.gov/fuels-registration-reporting-and-compliance-help/rin-trades-and-price-information | No numeric D3 price in the page text; prices sit in a Qlik dashboard. |
| W5 | search: D3 RIN price 2026 … | Secondary summary: EPA's 2026–27 rule analysis used D3 = $2.40, described as the Jan–Dec 2025 average. Not verified on a primary page. |
| W6 | https://www.govinfo.gov/content/pkg/FR-2026-04-01/html/2026-06275.htm (first 100k chars) | "reduce the 2025 cellulosic biofuel volume from 1.38 billion RINs to 1.21 billion RINs". For 2026–27: "CWCs would not be available as a compliance mechanism for obligated parties in these years absent a future action". |
| W7 | https://www.epa.gov/fuels-registration-reporting-and-compliance-help/cellulosic-waiver-credits-under-renewable-fuel-standard-program | HTTP 404. |
| W8 | https://www.epa.gov/node/97225 (CWC page) | CWC price: 2022 $2.31; 2023 n/a; 2024 $1.61; 2025 $1.91. |
| W9 | search: EREF national average MSW tipping fee 2025 | Trade press citing EREF: 2024 $62.28/t; 2023 $56.80 unweighted and $57.63 weighted; private sites ~34% above public. Corroborates R3's second-hand figures; still secondary and T4. |
| W10 | search: landfill leachate cost per gallon | Trade press, secondary: off-site haul and treat $0.05–0.20/gal; POTW ~$0.01/gal; on-site $0.02–0.15/gal; PFAS RO residuals $0.10–2/gal. No EREF per-gallon figure found. |

W3 slide 4 text: "1 million tons of MSW generates LFG that could be used to produce: ~0.78 megawatts (MW) of electricity -or- ~432,000 cubic feet per day of LFG -or- 433,700 gallons of gasoline equivalent (GGEs) per year of CNG".

**Not done**
- No primary 10-K fetch. E101–E103 and E119–E120 stay FACT-R, apart from the capacity totals that R3 marks Vd.
- No Henry Hub fetch. The commodity gas value is a minor term (see C04).
- No primary leachate-generation dataset.

## METHOD AND DEFINITIONS

**Quantity reported**
- **Δ$/yr** is the cash-converted improvement in annual consolidated cash that a better decision policy achieves over a
  competent but unoptimised baseline. It is not the cost or revenue pool the lever acts on.
- L14 (expansion) is reported as a present value (PV), not a per-year figure.
- Implementation and run costs are not netted, except in L08. E135 pilot costs are $50k–$1M per use case
  (illustrative).

**Archetypes**

| | Inputs (H = range chosen by this pass) | Derived central values |
|---|---|---|
| FL-1 | Revenue $150–300M; 100–200 routes; 250–300 route-days/yr. Route-day cost before disposal $900–1,400 (DR1 $110–115/truck-h × 8–12 h). 12–25 t/route-day (H). Landfill 0.5–1.5 Mt/yr, 8–40 yr life (H), 8–35 Mt waste in place (H). | Collected tons ≈ 0.67 Mt/yr; collection revenue ≈ $1.1M per route-year. |
| FL-2 | 0.8–1.2 Mt/yr. Tip $40–85/t: TX average $45.15 (R3, Vd); EREF 2024 $62.28 (W9, secondary); Northeast $84.44. Life 5–40 yr; 10–40 Mt waste in place. | |
| FL-6 | Revenue $9.47–25.2B, from WCN to WM (DR1:38; E102). Collection revenue $6.75–15.42B (DR1:58; E102). Airspace use 86–170 M cy/yr: Republic 86 M cy (E120) up to WM 127.7 Mt ÷ ~0.75 t/cy. 8–20% of airspace use is at sites with 3–10 yr life; the rest at 30–60 yr (E119; R3 §2.9 Republic average 56 yr). | |

FL-1 route-day cost build-up, central (`derived_anchors.txt`):

| Item | Basis | $/route-day |
|---|---|---|
| Labour | $25.39/h (E113) × 1.40 load × 10.5 h | 373 |
| Truck | $450k (E111) × CRF(7%, 10 yr) × 1.1 spares ÷ 260 days | 271 |
| Fuel | 32 gal × $5.695 (E221) | 182 |
| Maintenance | H | 150 |
| **Total** | | **≈ 977** |

**Airspace scarcity value per cy saved today**
- V_cy = m × ((1+g)/(1+r))^T.
- m is the end-of-life contribution per cy: $14–32.5 (E123).
- r is the real discount rate (5–8%); g is real growth in airspace value (0–2%); T is remaining life.
- Each draw uses a single T per site. FL-6 uses a two-tier mixture of short-life and long-life sites.

**Clocks:** Event (ticket, lift, load) · Day · Week · Month (billing and commercial cycle) · Quarter · Year (budget,
contract, procurement) · Decade(s) (airspace, permits, closure).

**Measurability grades:** H high · M medium · L low · N none.

| Setting | H | M | L |
|---|---|---|---|
| (a) Gym (G) | Deterministic logistics or accounting whose inputs a shadow can calibrate. | Needs a fitted behavioural or physical sub-model; the gym must vary its misspecification. | Exogenous, political or strategic; scoreable only as scenario families. |
| (b) Shadow (S) | The operator's own data can score the agent's recommendation within the lever's clock, using a replayable counterfactual. | | |

- A read-only shadow cannot realise cash. Realised Δ is observable only when the human operator adopts the
  recommendation; otherwise the shadow scores forecasts or replayed counterfactuals.
- (c) Public (P): public data can see the decision's outcome, not merely its exposure. R3 §7 and E222 list what is not
  public.

## LEVER TABLE

$/yr cells show the p10–p90 range of Δ$/yr, with the p50 in brackets. Inputs are mostly illustrative or HYPOTHESIS, so
read magnitudes to about ×2–3.

| Lever | Clock | $/unit range | FL-1 $/yr | FL-2 $/yr | FL-6 $/yr | Dominant inputs (swing share) | Measurability G / S / P |
|---|---|---|---|---|---|---|---|
| L01 Route density and balancing, disposal-trip scheduling | Day→Month | $900–1,400 per route-day removed (cash-converted only if a truck/driver pair or shift goes) | 0.48–1.9M (0.96M) | n/a | 10–55M (24M) | route-days removed fraction (57%); routes (23%); route-day cost (14%) | H / H / N |
| L02 Payload: weight vs volume (E504) — overlaps L01 | Event→Year | disposal-trip cost $6–24/t collected; gain 1–6% of it | 0.15–0.55M (0.29M) | n/a | 5.1–20M (10M) | payload gain (28%); t/route-day (18%); trip hours (17%) | H / H / N |
| L03 Fleet sizing and spares | Month→Year | $45–95k capital charge per truck-yr; $354–537k one-time per truck (E111) | 0.10–0.36M (0.19M) | n/a | 3.3–13M (6.5M) | Δ spare ratio (50%); capital charge (26%) | M / M / L |
| L04 Maintenance (preventive/predictive) | Day→Year | pool 7–11% of collection revenue (E114 weight 9%); Δ 1–10% of pool | 0.42–1.3M (0.74M) | n/a | 9.7–41M (20M) | Δ fraction (48%); revenue (27%) | M / M / N |
| L05a Fuel efficiency — overlaps L01 | Day→Year | fuel 4–7% of collection revenue; Δ 2–5% | 0.16–0.42M (0.26M) | n/a | 10–29M (17M) | Δ fraction (39%); revenue (29%) | H / H / N |
| L05b Fuel-type transition (CNG/RNG, BEV) — **sign uncertain** | Year→Decade | −$15k to +$20k per converted truck-yr (H) | −0.72 to +1.1M | n/a | −43 to +66M | per-truck Δ, i.e. the sign (86%) | L / L / M (prices only) |
| L06a Overtime — part of L01 | Day→Week | $10–25k OT per route-yr (E138 $15k); Δ 3–25% | 0.20–0.62M (0.35M) | n/a | 4.4–17M (8.6M) | OT per route; Δ fraction | H / H / N |
| L06b Safety, claims, insurance | Event→Year | risk cost 2–5% of revenue (H; no evidence row); Δ 2–20% | 0.34–1.3M (0.67M) | n/a | 9.4–41M (20M) | Δ fraction (48%); risk-cost share (30%) | L / M / L |
| L06c Crew-size automation (rear-load to one-driver ASL) | Year→Decade | $35–70k per converted route-yr | 0.32–1.3M (0.65M) | n/a | 3.4–21M (8.4M) | number of convertible routes (76%) | H / M / L |
| L07 Customer pricing with churn geography (E116) | Month→Year | 0.4–3% of open-market collection revenue per cycle (churn × Δ removable-cost share) | 0.65–2.3M (1.2M) | n/a | 19–79M (39M) | churn rate (35%); removable-cost gap, concentrated vs scattered (26%) | M / L–M / N |
| L08 Revenue assurance (leakage, surcharges, overages, contamination fees) | Event→Month | valid collectible leakage: 0.25–1.0% of revenue (FL-1, E137); 0.1–0.5% (FL-2 scale house); 0.05–0.3% (FL-6) | 0.50–1.9M (0.98M) | 0–0.20M (0.07M) | 3.4–37M (14M) | leakage rate (68%); revenue (32%) | M / H / N |
| L09 Transfer and long-haul routing | Day→Year | $0.3–3/t transferred (E118 table spread) | 0.13–0.76M (0.32M) | n/a | 6.6–40M (16M) | $/t gain (44%); transferred share (21%) | H / H / L |
| L10 Internalization (own vs third-party outlet per ton) | Month→Decade | benefit/t = tip − opex − cell/closure − V_cy/AUF: p10–p90 $5–42/t, p50 $22 (E125 illustration $33); negative in 4% of FL-1 draws (`l10_benefit_check.txt`) | 0.15–1.7M (0.62M) | n/a (demand-side risk) | 5.5–42M (16M) | Δ internalization rate (23%); external tip (22%) | M / M / L |
| L11 Compaction (AUF), cover/ADC, settlement recovery | Day→Decade | V_cy p10–p90: $3.2–15/cy (FL-1); $3.6–18 (FL-2); $2.5–7.1 (FL-6) | 0.14–1.0M (0.40M) | 0.19–1.3M (0.54M) | 2.5–15M (6.2M) | fraction of cy saved (24–34%); **remaining life T** (22–26%); m | M / M / L |
| L12 Cell sequencing and construction timing | Year→Decade | cell $6–12/cy (E122 $8) × 0.1–1 yr deferral × r | 0.19–0.85M (0.42M) | 0.24–0.85M (0.48M) | 8.6–35M (19M) | deferral (31–42%); cell cost (18–22%) | M / L / L |
| L13 Airspace pricing and special-waste acceptance | Event→Decade | hidden airspace cost of low-density waste 0.3–1.5 extra cy/t × V_cy ≈ $1–27/t; 10–60% captured | 0.13–1.2M (0.42M) | 0.18–1.5M (0.56M) | 5.0–35M (14M) | **T** (18–20%); special-waste share; capture | M / L / L |
| L13b Gate-rate (third-party tip) pricing vs retention, per firm (E126) | Month→Year | 0.3–3% of external landfill revenue | 0.15–0.89M (0.37M) | 0.33–1.5M (0.70M) | 5.8–29M (13M) | Δ pricing fraction (56–63%); external revenue | L–M / L–M / L (OH, NC posted only) |
| L14 Expansion permits (**PV**, not per year) | Decade(s) | $10–25/cy net × p(approve) 0.3–0.9 × PV factor | PV 10–110M (41M) | PV 13–138M (54M) ≈ 3.9M/yr annuity at 6%, 30 yr | PV 0.24–1.1B (0.59B) | **T** (22–28%); p(approve) (15–17%); net $/cy | L / N / M (status only) |
| L15a LFG collection efficiency and wellfield uptime | Day→Year | $5–25 net per MMBtu; 40–90k MMBtu/yr per Mt waste in place (W3: ~79.8k HHV); +2–6 pts η | 0.15–1.0M (0.39M) | 0.18–1.2M (0.47M) | 7.8–20M (13M) | net $/MMBtu (33%); waste in place (30%); Δη (21%) | M / H / M (HH at risk, E203) |
| L15b RNG attribute placement and offtake share (**only if an RNG project exists**) | Month→Year | 12.99 D3 RINs per MMBtu (LHV) × $1–3 = $13–39/MMBtu gross; Δ share 5–20% | 0.67–4.0M (1.6M) | 0.83–4.7M (2.0M) | 7.0–21M (12M) | waste in place (34%); share (32%); D3 price (24%) | L / L / M (prices only) |
| L16 Leachate cost | Day→Decade | $0.02–0.20/gal (W10, secondary); 4–80M gal/yr per ~1 Mt/yr site (H) | 0.04–0.89M (0.20M) | 0.04–0.89M (0.20M) | 1.9–43M (9.2M) | gallons, i.e. climate and open area (52%); $/gal (35%) | M / M / L |
| L17 Closure/post-closure funding, financial-assurance instruments | Year→Decades | 0.1–1%/yr cost spread on the FA amount; FL-6 liability ≈ $1.6–2.3B from E120 accretion | 0.08–0.41M (0.18M) | 0.08–0.41M (0.18M) | 2.3–8.2M (4.3M) | spread (54–84%); FA amount | M / L / M (FL FA file; 10-K ARO) |
| L18 MRF yield, residue and processing-fee contracts | Day→Year | $100–210/t per residue point recovered (commodity $60–140 + disposal $40–70) | 0.11–0.49M (0.23M) | n/a | 7.0–27M (14M) | Δ residue (41–47%); MRF tons (30–39%) | M / M / L |
| L19 Scrap metal recovery and sale (UBC eddy current; ferrous) | Day→Month | Al UBC $1,100–1,800/t (H); ferrous $80–200/t net (H) | 0.06–0.21M (0.11M) | 0.06–0.24M (0.12M) | 2.7–9.0M (5.0M) | capture gains; metal share | M / M / L |
| L20 Municipal contract bidding and escalators (E114, E117) | Year→Decade | 0.3–2%/yr of municipal revenue (cost basket vs index gap captured at bid) | 0.25–0.95M (0.49M) | n/a | 9.4–33M (18M) | Δ fraction (47%); municipal share (24%) | L / L / M (bids and contracts public) |
| L21 M&A tuck-ins (selection, price, synergy realisation) | Quarter→Decade | 5–30% of acquired EBITDA (DR1:421–428 illustration = 31%) | 0.12–1.0M (0.35M) recurring | n/a | 3.7–36M (11M) recurring | acquired revenue (49–53%); synergy share (38–41%) | L / L / L |

**Side sums** (non-overlapping per-year levers, excluding L02, L05a, L06a, L05b and L14; independent draws, so these
are upper-envelope sums, not forecasts)

| Archetype | Collection and commercial side | Landfill, energy and materials side | Landfill-side share |
|---|---|---|---|
| FL-1 | 6.1–10.7M (8.2M) | 2.2–5.0M (3.3M) with no RNG project; 3.4–8.2M (5.2M) with one | 20–40% without RNG; 28–52% with |
| FL-2 | — | 2.6–5.7M (3.9M) without RNG; 4.0–9.5M (6.1M) with | — |
| FL-6 | 159–317M (226M) | 82–163M (113M) without RNG | 24–46% |

FL-6 per-year total p50 ≈ $340–350M ≈ 7% of Republic's R&W adjusted EBITDA of $4.94B (E103).

## CANDIDATE CLAIMS

### P01-FQ-value-levers-C01
- **Type:** deductive.
- **Statement:** Airspace scarcity value per cubic yard is driven mainly by remaining life and the discount rate.
  - The contribution per cy (DR1's $14–32.5/cy, E123) matters less once the value is discounted to today.
  - With r − g = 3–7%, the discount factor is 0.74–0.51 at T = 10 yr and 0.33–0.08 at T = 38 yr.
  - So the undiscounted $32/cy opportunity cost in E123/E124 overstates the PV by about 1.3–2× at 10 yr of
    remaining life and about 3–13× at WM's weighted 38 yr (E119).
  - Model p10–p90 for V_cy: $3.2–15/cy (FL-1), $3.6–18/cy (FL-2), $2.5–7.1/cy (FL-6 portfolio).
  - DR1's airspace-analytics example (DR1:541: 1% of 20 M cy × $20 = $4M) becomes about $1.6–2.7M at the implied
    T ≈ 13 yr (20 M cy at ~1.5 M cy/yr), unless the $20 was already a PV.
- **Scope:** per-cy value of capacity saved today at a single site, real terms; regimes without a feasible expansion.
  Where expansion is likely, the value is capped by the replacement cost premium, which is lower still.
- **Evidence:** E123, E124, E119, R3 §2.9 (Republic average 56 yr); DR1:278, :541, :620–624;
  `repro/P01-FQ-value-levers/airspace_pv.csv`.
- **Inference:** the airspace consumed now is lost at the end of the site's life, so it is valued at end-of-life
  contribution discounted over T years.
- **Assumptions:**
  - The binding capacity loss happens at end of life, not through a near-term daily-tonnage cap.
  - Real r is 5–8%.
  - End-of-life contribution grows at 0–2% real.
- **Alternative/defeater check:**
  - (i) If a site is capacity-constrained now (permit daily limits, E127 Coventry 600 kt/yr), saved airspace has
    near-term value. That raises V_cy toward undiscounted m. This is the short-T regime the model already covers.
  - (ii) If tip fees rise faster than r (g ≥ r), the discount vanishes. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for
    evidence of sustained real tip growth ≥ 5%/yr: EREF 2023 was −3%, 2024 +10% (W9).
- **Resolution/reversal:** reverses if evidence shows real airspace value growing at about r, or if operators' own
  airspace valuations (diligence models) use undiscounted marks deliberately.
- **Materiality:** high. This sets the gym's airspace terminal mark and the sign of L13 (see C02). A constant $/cy
  mark is wrong by up to an order of magnitude across sites.
- **Uncertainty:** inputs are illustrative (m, r, g). The structural point (T dominates) holds over the whole range;
  `lever_table.csv` swing shares put T at 18–28% for L11, L13 and L14.

### P01-FQ-value-levers-C02
- **Type:** deductive.
- **Statement:** The sign of DR1's special-waste example (E124: −$17.5M "before discounting") cannot be determined from
  the inputs E124 states.
  - Discounted, the contract's NPV crosses zero at T* ≈ 10–19 yr of remaining life without the contract
    (r 5–8%, g 0–2%).
  - E124 gives 10 M cy remaining but not the annual consumption rate.
    - At 1.5 M cy/yr (T ≈ 6.7 yr), NPV is −$5.9M to −$12.0M.
    - At 0.5 M cy/yr (T = 20 yr), NPV is +$0.4M to +$9.4M.
- **Scope:** E124's numbers (500 kt over 5 yr, $45/t, 0.40 t/cy, $32/cy), no expansion.
- **Evidence:** E124; DR1:620–624; `repro/.../e124_signflip.csv`, including the T* rows.
- **Inference:** contract contributions arrive in years 1–5; the opportunity cost arrives at end of life.
- **Assumptions:**
  - Flat real contribution.
  - The opportunity cost is the end-of-life contribution foregone, concentrated at T.
- **Alternative/defeater check:** if capacity binds through a daily or annual tonnage limit (not life), the foregone
  MSW is displaced during years 1–5 and the undiscounted reading holds. E124 does not state which constraint binds.
  NONE_IDENTIFIED otherwise.
- **Resolution/reversal:** settled per site by remaining life, the binding constraint (life vs daily cap) and the
  expansion regime.
- **Materiality:** high for gym design (PU-6). The same accept/reject policy is value-creating or value-destroying
  depending on hidden site state. The gym therefore needs a per-site T, r and expansion regime, varied as a
  misspecification family. One fixed exploit test is not enough.
- **Uncertainty:** arithmetic is exact given the inputs; the inputs are illustrative.

### P01-FQ-value-levers-C03
- **Type:** observation (triangulation by a different method).
- **Statement:** DR1's "cell/closure economic cost" of $12/t (E125) agrees within ~1.5× with Republic's book data.
  - Republic 2025 depletion and amortisation of $547M plus accretion of $114M over 86 M cy consumed (E120) =
    $7.69/cy, or $10.3–12.8/t at 0.60–0.75 t/cy.
  - DR1's engineering cell illustration (E122) gives $11.4–16.0/t.
  - The book depletion rate ($6.36/cy) is about 6× net book investment per remaining cy ($1.01/cy, E120).
    HYPOTHESIS: if the depletion rate is uniform, about $27B of Republic's ≈$32B depletable base is future
    development and capping spend, not sunk cost. Cell capex timing (L12) is therefore a first-order cash term at
    landfill-heavy archetypes.
- **Scope:** Republic FY2025 aggregates; book, not marginal.
- **Evidence:** E120, E122, E125; `repro/.../derived_anchors.txt`.
- **Inference:** under units-of-consumption depletion, the rate equals (net book + estimated future development) ÷
  remaining capacity.
- **Assumptions:**
  - The $547M is mostly depletion; it includes amortisation of capitalised capping and closure.
  - The rate is uniform across sites (it is not; it is site-weighted).
- **Alternative/defeater check:** the $547M may include non-landfill amortisation, which would inflate $/cy. Bounded
  by Republic's 10-K landfill note, not fetched. HYPOTHESIS for the 6× decomposition.
- **Resolution/reversal:** Republic 10-K note on "estimated future development costs" and landfill depletion
  components.
- **Materiality:** medium. It validates the E125 structure that L10 uses. It also supports modelling cell capex
  explicitly rather than as a depletion rate.
- **Uncertainty:** FACT-R inputs; the conversion density is assumed.

### P01-FQ-value-levers-C04
- **Type:** observation and deductive.
- **Statement:** At an RNG-equipped landfill, federal D3 attribute value is a first-order, policy-clocked term. It is
  larger than DR1's RNG illustration implies.
  - LMOP (W3, verified) gives 433,700 GGE/yr of CNG per 1 Mt MSW, about 49,400 MMBtu (LHV).
  - At 77,000 Btu LHV per RIN, that is about 642k D3 RINs per Mt of waste in place per year.
  - At D3 $1.61–2.40 that is $1.0–1.5M per Mt per year gross:
    - $1.61 and $1.91 are the 2024 and 2025 CWC prices (W8, verified), used here as D3 proxies.
    - $2.40 is EPA's 2025-average analysis input (W5, secondary).
  - Per MMBtu, that is $21–31 gross against DR1's assumed $8/MMBtu (E130): 2.6–3.9× higher before any producer or
    dispenser share.
  - An FL-2 holding 10–40 Mt in place therefore carries a gross attribute pool of about $10–60M/yr, the same order as
    its tip revenue of about $32–102M.
  - The contract-share lever (L15b) is FL-2's top per-year lever in 75% of draws when a project exists.
  - For 2026–27, CWCs are not available absent future action (W6), so this exposure depends on RFS, 45Z (2025–2029,
    E130) and the market.
- **Scope:**
  - Landfills whose gas is upgraded and placed as transport fuel.
  - 542 operational LFG projects at 488 landfills (E205); not all are RNG.
  - The national RNG D3 pool is ~1.06B RINs through Oct 2026 (E219).
- **Evidence:** W3, W5, W6, W8; E130, E205, E219; `repro/.../derived_anchors.txt`.
- **Inference:** unit chain from GGE to MMBtu to RINs, times price.
- **Assumptions:**
  - 0.114 MMBtu per GGE.
  - The 77,000 Btu LHV/RIN equivalence: a regulatory constant recalled, FACT[U], not fetched.
  - The LMOP rule of thumb's "1 million tons" refers to waste in place of typical age.
- **Alternative/defeater check:**
  - (i) The net-to-producer share may be 50–80% of gross, which still leaves 1.3–3× DR1's $8.
  - (ii) DR1's $8 could be a deliberately post-share or post-policy-risk figure. DR1:344 labels it illustrative, with
    no basis given.
  - (iii) D3 prices are volatile (OPIS via W5). NONE_IDENTIFIED that removes the order-of-magnitude point.
- **Resolution/reversal:** EPA EMTS weekly D3 price series (R3 §2.6) and any public RNG offtake terms. Reverses if
  2026 D3 trades below about $0.6 per RIN.
- **Materiality:** high for FL-2, the wedge and gym design. RNG attribute prices must be exogenous scenario paths. The
  score must use paired seeds with the same credit path, so a policy is not rewarded for credit-price luck.
- **Uncertainty:** price level ±50%; RNG-project presence is site-specific.

### P01-FQ-value-levers-C05
- **Type:** forecast and deductive (ranking).
- **Statement:** For FL-1, a point ranking of levers is not robust, but a tier ranking is.
  - Excluding L15b (no RNG project), no lever is top in more than 29% of draws.
  - Top tier: L07 pricing with churn geography, L01 route-day removal, L08 revenue assurance and L10
    internalization. Each is in the top 3 in 26–63% of draws; p50 is $0.6–1.2M/yr each.
  - Bottom tier: L03 spares, L09 transfer routing, L16 leachate, L17 FA instruments, L18 MRF and L19 scrap. Each is
    below $0.35M p50 and in the top 3 in at most 7% of draws.
  - The collection and commercial side carries 60–80% of FL-1's per-year Δ.
- **Scope:** FL-1 as defined; per-year levers only (L14 is excluded and is PV $10–110M).
- **Evidence:** `repro/.../rank_robustness.csv` (FL-1 rows); E116, E137, E138, E125.
- **Inference:** Monte Carlo with shared base inputs per draw.
- **Assumptions:**
  - Improvement fractions are independent across levers. Real overlap (L01, L02 and L06a) is excluded from the
    ranking.
  - The ranges are as stated.
- **Alternative/defeater check:** correlated improvements would compress the tiers but would not reorder them.
  Widening any single improvement fraction by 2× moves at most one lever across a tier boundary. That was checked by
  inspecting the swing shares, not by a full rerun.
- **Resolution/reversal:** four data would rank the top tier:
  - (a) the cash-converted fraction of route-days removed in a controlled pilot (E138 design: 20–30 routes, 6–8 weeks
    of baseline);
  - (b) the valid collectible leakage rate on a cash basis (E137);
  - (c) the fraction of churn that removes a route after a price action;
  - (d) the site's T and expansion regime.
- **Materiality:** high for the wedge. A point ranking from this table would be the characteristic overreach.
- **Uncertainty:** the improvement fractions are HYPOTHESIS (see C08).

### P01-FQ-value-levers-C06
- **Type:** deductive.
- **Statement:** For the merchant landfill (FL-2), long-run value is dominated by two state variables a 24-month shadow
  cannot score: expansion-permit state and RNG/policy state.
  - L14 expansion option PV: p10–p90 $13–138M, p50 $54M, ≈ $3.9M/yr annuity-equivalent.
  - That equals the sum of all per-year operating levers without RNG: $2.6–5.7M, p50 $3.9M.
  - The per-year airspace levers are co-equal, each at $0.4–0.7M p50: L11 compaction, L12 cell timing, L13 special
    waste, L13b gate rate and L15a gas efficiency. None is top in more than 32% of draws.
- **Scope:** FL-2 as defined. How much of the L14 option value is due to decisions, rather than to the site's
  permittability, is not identified.
- **Evidence:** `repro/.../lever_table.csv` and `rank_robustness.csv` (FL-2 rows); E119 (WM pursuing expansions at 15
  sites); R3 §2.9 (Republic 155 M cy probable expansion at 12 sites).
- **Inference:** PV of the expansion's contribution, realised from year T, times p(approve), minus permit cost.
- **Assumptions:**
  - p(approve) 0.3–0.9 (H).
  - Net margin $10–25/cy (H, from E123 less E122 cell cost).
  - Permit cost $2–15M (H).
- **Alternative/defeater check:** if regulators treat expansion as near-certain (p → 1) and cheap, L14 collapses into
  ordinary cell capex. NONE_IDENTIFIED evidence either way in accessible rows. The p(approve) distribution is the
  missing datum.
- **Resolution/reversal:** state permit-docket outcome history (approval rates and durations). That is public in
  principle (R3 §7) but uncollected.
- **Materiality:** high. The FL-2 gym needs permit-state scenario families. A shadow at a merchant landfill can score
  only fast proxies: AUF, gas η, leachate, gate-rate retention.
- **Uncertainty:** wide, about ×10 across p10–p90.

### P01-FQ-value-levers-C07
- **Type:** deductive.
- **Statement:** At FL-6, airspace value is concentrated in a small share of sites.
  - At central inputs, short-life sites (14% of airspace use, T ≈ 5.5 yr) carry 54% of the portfolio's PV scarcity
    value.
  - The portfolio-average V_cy (p50 $4.2/cy) therefore misleads.
  - FL-6's per-year Δ is led by L07 pricing with churn geography: top in 39% of draws, top 3 in 70%, p50 $39M.
  - The collection side is about two thirds of FL-6's per-year Δ.
- **Scope:** an FL-6 shaped like WM or Republic; per-year levers.
- **Evidence:** E119 (24 of 253 WM sites with 0–5 yr life; 94 with 41+ yr, via R3 §2.9); E120;
  `derived_anchors.txt`; `rank_robustness.csv`.
- **Inference:** discounting with a two-tier life mixture.
- **Assumptions:**
  - 8–20% of airspace use at short-life sites. This is H, derived from site counts, not volumes.
- **Alternative/defeater check:** if short-life sites are small sites with little volume, their share of use is below
  8%. The concentration claim weakens but persists while their T stays well below the long-life tier.
- **Resolution/reversal:** volume-weighted life distribution (10-K life buckets × site tons; GHGRP HH per-site tons,
  E202).
- **Materiality:** medium-high. FL-6 airspace policies should be scored per site tier, not on portfolio averages.
- **Uncertainty:** the tier shares are H.

### P01-FQ-value-levers-C08
- **Type:** observation (about the evidence base).
- **Statement:** In 17 of the 26 lever rows (L01…L21 with sub-levers; majority across archetypes), the input with the
  largest swing is the decision-attributable improvement fraction:
  - route-days removed, payload gain, spare Δ, maintenance Δ, fuel Δ, per-truck transition Δ, OT reduction, claims Δ;
  - leakage rate, $/t transfer gain, internalization Δ, cy saved, deferral, gate-pricing Δ, FA spread, residue Δ,
    escalator gap.
  - In the other nine rows the top input is an exposure or site-state term: L06c, L07, L13, L14, L15a, L15b, L16,
    L19 and L21. Remaining life T tops L13 and L14.
  - No MOR_CASE row measures any of these; DR1's values for them are illustrative (E135–E138).
  - The exposure pools are reasonably anchored: routes, revenue, tons, airspace use, waste in place, wages, truck
    prices.
- **Scope:** this pass's lever set.
- **Evidence:** `repro/.../lever_table.csv` ("dominant" column); E135 ("illustrative underwriting ranges, not quotes").
- **Inference:** one-at-a-time swing shares.
- **Assumptions:** the input ranges are as stated. Swing shares depend on the relative widths of the ranges, which this
  pass chose.
- **Alternative/defeater check:** narrower improvement ranges would hand dominance to the exposure terms. But nothing
  in the evidence justifies narrowing them. NONE_IDENTIFIED.
- **Resolution/reversal:** pilot or shadow measurements of any improvement fraction, especially L01, L08 and L15a,
  which can be measured within months.
- **Materiality:** high for downstream consumers.
  - Gym scoring weights should not be per-lever weights taken from this table or from E135's ranking. They should
    emerge from cash and PV accounting inside the sim.
  - North-star metrics should be the improvement fractions themselves, measured.
- **Uncertainty:** structural; low.

### P01-FQ-value-levers-C09
- **Type:** observation; the test is hand-graded.
- **Statement:** The sibling "value–measurability inversion" (E016) transfers only partly to waste.
  - Spearman correlation between p50 value and shadow-measurability grade:
    - FL-2: −0.65 (n = 11), so the inversion holds;
    - FL-1: −0.11 (n = 22) and FL-6: −0.03 (n = 22), so it is essentially absent.
  - The reason: two top-tier collection levers are also highly shadow-measurable on a Day-to-Month clock.
    - L01 route-day removal: route hours, OT and truck count are observable daily.
    - L08 revenue assurance: cash collected per validated exception.
  - Pricing (L07), airspace (L13, L14) and M&A (L21) do follow the inversion.
- **Scope:** per-year Δ; L14 included as an annuity.
- **Evidence:** `rank_robustness.csv` (spearman rows); measurability grades in this file's table; E016; E222 (what is
  not public).
- **Inference:** rank correlation.
- **Assumptions:** the grades are this pass's judgement (H = 3 … N = 0); L07 = 1.5 and L13b = 1.5.
- **Alternative/defeater check:**
  - Regrades, recomputed: L08 to M (if cash realisation, not detection, is the test) gives FL-1 −0.18 and FL-6 −0.05.
    L01 and L08 both to M gives −0.24 and −0.12. L07 to L gives −0.15 and −0.07. FL-2 stays at −0.60 to −0.65. The
    qualitative split survives all four.
  - An independent grader could disagree. NONE_IDENTIFIED evidence that L01 is poorly shadow-measurable: DR1:471
    describes a 20–30-route controlled pilot.
- **Resolution/reversal:** independent regrading of the G/S/P columns by another pass. The claim reverses if ρ < −0.4
  for FL-1 under that grading.
- **Materiality:** medium-high for the wedge. For integrated operators there is a lever set that is both high-value and
  shadow-measurable: route-day removal, revenue assurance and gas wellfield η at sites with a gas system. Landfill
  levers need gym plus terminal marks.
- **Uncertainty:** subjective grades; small n.

### P01-FQ-value-levers-C10
- **Type:** observation; a consistency failure in a case row.
- **Statement:** E134's WM fleet figure is inconsistent with WM's collection revenue.
  - E134 says ">5,000 vehicles … ~90% of core collection fleet". That implies about 5,560 core vehicles.
  - Against $15.42B of collection revenue (E102), that is about $2.8M per vehicle-year.
  - Casella's ">2,000 front-line trucks" (E134) against $1.84B total revenue (DR1:38) gives ≤ $0.92M.
  - This pass's FL-1 build-up gives about $1.1M per route-year.
  - The 3× gap means E134 should not anchor FL-6 route or fleet counts until resolved.
- **Scope:** E134 as transcribed by DR1.
- **Evidence:** E102, E134, DR1:38, :446; `derived_anchors.txt`.
- **Inference:** revenue per vehicle.
- **Assumptions:** "core collection fleet" means all collection routes.
- **Alternative/defeater check:** "core collection fleet" may be a defined subset, for example camera-eligible
  front-line trucks in certain lines. That is plausible and would remove the inconsistency.
- **Resolution/reversal:** WM 10-K or sustainability-report vehicle count by line of business.
- **Materiality:** medium. It affects FL-6 scale anchors and any per-route lever scaled from vehicle counts (L01, L03).
- **Uncertainty:** depends on the definition; flagged, not concluded.

### P01-FQ-value-levers-C11
- **Type:** design option.
- **Statement:** A scoring design follows from C01, C02, C04, C07 and C08.
  - Score policies in consolidated cash plus terminal marks.
  - The airspace mark V_cy(T_site, r, g, expansion regime) is a hidden per-site variable drawn from misspecification
    families (E015). It is not a constant $/cy.
  - A fleet-condition mark stops maintenance deferral being scored as margin (DR1:412, "deferral masquerades as
    margin").
  - Credit prices (D3, 45Z) are exogenous paths shared across paired seeds.
  - The internal transfer-price invariance test (E403) runs as a gate.
  - Per-lever weights do not appear anywhere.
- **Scope:** gym scoring for PU-6; this does not choose the wedge.
- **Evidence:** C01, C02, C04, C07, C08; E015, E017, E403.
- **Inference:** a constant airspace mark mis-signs L13 within T ≈ 10–19 yr (C02). Per-lever weights would encode
  HYPOTHESIS improvement fractions (C08).
- **Assumptions:** the gym can carry site-level hidden state.
- **Alternative/defeater check:** a simpler scorer (current-period EBITDA plus fixed marks) is cheaper. It fails C02's
  sign test. NONE_IDENTIFIED alternative that passes C02 without per-site T.
- **Resolution/reversal:** a gym exploit test in which an agent accepts low-density waste at a long-life site and at a
  short-life site. The scorer must rank the two accepts with opposite signs.
- **Materiality:** high; loss-function item (1) in Part 0.
- **Uncertainty:** design; low epistemic risk.

### P01-FQ-value-levers-C12
- **Type:** question.
- **Statement:** L06b (safety, claims and insurance) is sized on a HYPOTHESIS: risk cost of 2–5% of revenue, with no
  MOR_CASE evidence row. Even so, it lands mid-tier at every archetype: FL-1 $0.34–1.3M, FL-6 $9–41M. Is
  risk-management cost large enough to rank with L01, L07 and L08?
- **Scope:** collection-heavy archetypes.
- **Evidence:** none beyond E113 and E134 (ADAS and cameras at majors); `lever_table.csv`.
- **Inference:** none; open question.
- **Assumptions:** the stated range.
- **Alternative/defeater check:** if risk cost is below 1.5% of revenue, L06b falls to the bottom tier.
- **Resolution/reversal:** self-insurance and claims expense as a share of revenue in WM, Republic and WCN 10-Ks, and
  FMCSA crash and inspection records per DOT number.
- **Materiality:** medium. It decides whether camera/ADAS safety belongs in the wedge.
- **Uncertainty:** high.

## NULL OR BLOCKED RESULT (partial)

**What is a competent null**
- A **point** ranking of levers within FL-1 and within FL-2 is a competent null (C05, C06).
- Tier rankings and the time-value structure are supported.

**Data that would rank the levers** (all private, E222)
- the cash-converted route-day removal fraction (L01);
- the valid collectible leakage rate (L08);
- route-removal elasticity of churn (L07);
- the per-site T, binding constraint and expansion regime (L11, L13, L14);
- RNG offtake share terms (L15b).

**Not attempted**
- MRF and scrap levers (L18, L19) are small at FL-1 and FL-2 under every input this pass found. They were not refined.
  MRF throughput and residue are not public (E218, E222).
- The pool for the fuel-type transition (L05b) is real, but its sign is not identified from accessible evidence. The
  credit, diesel and CNG spread is the missing datum.
