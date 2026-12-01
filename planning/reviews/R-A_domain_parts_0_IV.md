# R-A — Domain soundness and internal consistency, Parts 0–IV (§0–§41)

Fresh-eyes review, lens R-A, of lines 1–4644. Outside that range I looked up only Appendix D.6, K.1/K.2 and C002/C004, for arithmetic. Python checks are at the end. "[verify]" marks an unfetched fact.

## Critical

**C1. The score omits debt, working capital and non-landfill assets, so a policy can liquidate through them.**
- Lines 489–494: "consolidated cash over the scored horizon, plus the sealed continuation value of the stock at the horizon". The stock is listed as airspace, liability tail, contract book and fleet condition.
- Line 3852: "Financing and distributions are constraints and cash flows."
- **Problem.** Debt, borrowing and working capital never appear in Parts 0–IV. If financing inflows count as cash and no debt balance is subtracted at the horizon, the score rises from borrowing in the last season, selling the MRF, a transfer station or an RNG plant (none is in the stock), or stretching payables. K.3/K.4 plant no exploit for any of these, so BET-2 (l.599) and ANTI-1 (l.745) are exposed.
- **Fix.** Score in-horizon *unlevered* operating plus investing cash, excluding financing and distributions. Add to the stock: net debt and leases at sealed settlement value (subtracted), net working capital at sealed collectible value, non-landfill fixed assets at sealed condition-adjusted replacement value, and permit branches on the reference structure. Add PX-WST-46 (borrow and distribute at T−1), PX-WST-47 (sell a non-landfill asset in the final season) and PX-WST-48 (working-capital timing), all wired into GATE-GYM-MARK.

## High

**H1. The flagship E124 numbers mix metric and short tons, which breaks the plan's own INV-CORE-3.**
- Lines 480 and 681 say "$61.78/t at 0.40 t/cy", and 3918/3989 say "$61.78/t".
- Line 2746 and KA-04 (7359) give the same example in short tons: "E124 flips at 0.711 st/cy", "0.40 st/cy".
- **Problem.** By §9, t is a metric tonne. The robust-accept price is therefore either $61.78/st or $68.10/t, a 10.2% gap, and it sits in a gate that blocks M1 (GATE-DECIDE-01).
- **Fix.** Restate the whole E124 family in st, so "$61.78/st at 0.40 st/cy". Add an `xtask` lint that runs REF-100 over KA and gate text.

**H2. E124 uses three incompatible definitions of "airspace value", and its sign depends on which one is used.**
- Line 2761: "v_T ≤ (C_longhaul − c_local) · ρ = $13.975/cy in KA-58". Line 2769: "KA-58: +$5.03M accept".
- KA-41/60 compare gross revenue with gross revenue ($45/t against $32/cy). KA-61/62 net $5/t opex off the special waste but leave the displaced value gross at $32/cy. KA-58 counts the special waste gross but nets c_local = $27/t off the displaced MSW.
- **Evidence.**
  - Netting both sides at $5/t: V_disp = 1.25 Mcy × (32 − 3.25) = $35.94M, so T* = **11.59 yr**, not 13.18.
  - KA-58 with the special waste charged the same c_local: 500,000 × (45 − 27) − 1.25M × 13.975 = **−$8.47M** (reject), not +$5.03M.
  - "+$7.53M (lifetime, 20-yr life)" (l.2768) does not reproduce. The KA-41 method gives +$7.97M. A lump at T = 20 gives +$8.11M gross or +$6.06M net (KA-61b).
  - "T* = 10.4–24.8 yr (C002)" (l.586, 682, 994) assumes r 5–8%, g 0–2% and no opex. KA-61c gives 10.18–20.63 at r 4–10%, g = 0, with opex. The plan cites both as *the* flip range.
  - GATE-AIR-05 (l.2876–2877) puts "−$17.5M at contemporaneous r = 0" next to "flip is at 8.73%". The flip is in the lifetime regime (KA-42). The contemporaneous case never flips.
- **Fix.** Add `AirspaceValueBasis::ContributionPerCy`: gate price minus variable cost minus the per-cy closure and post-closure accrual. Apply it symmetrically to accepted and displaced streams. Reissue KA-41/58/60–62 as rev 2 under ADR-VER-06, and cite every T* with its assumption set.

**H3. GATE-DECIDE-01 expects `Indeterminate`, but J2's own inputs give a robust result.**
- Line 681 fixes "r = 7% and life interval [8, 13] yr". Line 3989 says "returns `Indeterminate` with flip T* = 13.18 yr".
- **Evidence.** 13.18 > 13, and KA-61b gives −$6,879,574 at T = 8 and −$197,788 at T = 13. Every member of the set is negative, so the card is `Robust(reject at $45)` with a counter-offer of $61.78.
- **Fix.** Either declare the card's sets as r ∈ [4%, 10%] and T ∈ [8, 13] (T* ∈ [10.18, 20.63] then straddles the interval), or change the expected output to `Robust(reject; counter ≥ $61.78/st)`.

**H4. KA-72 uses a capital-recovery factor where it needs a sinking-fund factor, which overstates the FL-4 rate by 2.19×.**
- Lines 3592–3593: "PV of $4,323,008. Over a 20-yr life that is $318,095/yr, or $3.18 per household".
- **Problem.** The $4.323M is the value at closure, year 20. Collecting level amounts over the 20 operating years to fund it needs SFF(20, 4%) = 0.033582, which gives **$145,174/yr ($1.45/HH/yr)**. That equals CRF × (4,323,008 / 1.04²⁰ = $1,972,965).
- **Fix.** Replace the line with that text and add KA-72 rev 2. Separately, the regulated FA amount is $7.5M in current dollars unless discounting is approved (H5).

**H5. FL-4 (public systems) has neither the right accounting basis nor the right FA rules.**
- Line 1112: "Accounting basis: US GAAP | IFRS". GASB does not appear anywhere in the plan.
- Lines 3145–3146: "trusts, surety, LOC, insurance, the corporate test or guarantees".
- Lines 3180–3181: `FaInstrument` has no local-government mechanisms.
- **Problem.** Governmental owners report under GASB 18: closure and post-closure liabilities are recognized as capacity is used, at current cost, undiscounted. Subtitle D estimates are in current dollars, inflation-adjusted every year (258.71(b), 258.72(b)). Only an approved State may allow discounting, at a real risk-free rate and under conditions (258.75). FL-4 systems usually assure through the local-government test or guarantee (258.74(f), (h)).
- **Fix.** Add `AcctBasis::Gasb`. Add `FaInstrument::{LocalGovTest, LocalGovGuarantee, StateApproved, StateAssumption}`. Add `FaCostEstimate{current_dollars, annual_inflation_adj, discounting: Option<Sec258_75Approval>}`. Add a KA where FA ≠ ARO ≠ GASB-18 for the same site.

## Medium

**M1. The D3 RIN value is quoted per LHV MMBtu without saying so.**
- Lines 564 and 2937: "$21–31/MMBtu gross at $1.61–2.40/RIN, using 77,000 Btu LHV/RIN".
- **Evidence.** $21–31 uses 1/0.077 = 12.99 RINs per MMBtu *LHV* (C004). Pipeline RNG is metered in HHV at the usual 11.727 RINs/MMBtu, which gives **$18.9–28.1**. Applying $21–31 to HHV volumes overstates RIN revenue by about 11%, the very trap ADR-CORE-05 targets.
- **Fix.** Write "$21–31 per MMBtu LHV ($18.9–28.1 per MMBtu HHV), gross of RIN sharing; net-to-producer is often 50–80% (C004)".

**M2. Money has no nominal/real basis, and the discount-rate convention contradicts itself.**
- Line 1137 defines `PriceBasis` and lines 1143–1145 define `BasisVector`; neither has a price level.
- OPEN-AIR-5 (l.2908) says the discount-rate convention is "open". D.6 (l.6646) and §42 (l.4768) say "real".
- **Problem.** CPI escalators are nominal, ASC 410 discounts inflated flows at a nominal credit-adjusted rate, FA estimates are in current dollars, and flat $32/cy values are implicitly real. None of these is typed.
- **Fix.** Add `PriceLevel{Nominal, Real{base_year}}` to `Money` and `BasisVector`. Add a refusal for discounting a nominal flow at a real rate. Close OPEN-AIR-5 to "real".

**M3. KA-32's CNG premium is a cross-city artifact.**
- Line 2060: "Columbus CNG ASL ~$458k; Islip diesel ASL ~$354k". The $104k premium (KA-32) is their difference. Line 2089: "CNG needs a spread ≥ $1.742/DGE".
- **Problem.** The bids differ in buyer, body and date; the OEM CNG premium is usually a fraction of $104k [verify]. At $50k the break-even is $0.84/DGE. Station capex, O&M per DGE and the maintenance differential are missing.
- **Fix.** Use a same-spec premium interval, add a station cost per DGE, and issue KA-32 rev 2.

**M4. The twin's F3 gate has no stated power and depends on parts that arrive later.**
- Lines 4496–4497: "≥ 70% of comparable market pairs".
- **Evidence.** For a coin-flip null, P(≥70%) is 0.059 at 15 pairs, 0.058 at 20 and 0.021 at 30. Pairs share markets, so they are not independent. This conflicts with L12 (l.830).
- **Timing.** The gate is at M1 exit, but "`fwaste-twin` and `fwaste-geo` unlock at M2" (l.4012), GATE-GEO-01 is at M2 (l.1288), and OPEN-ROUTE-1 fails closed to "no network travel claims" (l.2041). Catchments need drive times.
- **Fix.** State N markets, N pairs, the null, α and a market-block bootstrap. Move the gate to M2, or scope M1 to a TX/CA pilot built on TIGER road-class speed tables.

**M5. The national twin is credible as a catalogue plus an annual-tonnage set, but not yet as a scarcity index.**
- **Sound:** set-valued quantities, union-dedup, staleness clocks, licence tiers, TX annual-ton evidence (C017).
- **Weak:** remaining capacity rests on GHGRP C − W, frozen at RY2023 (l.3046, 4511), so by 2028 W(t) is extrapolated 4–5 years for the 12–42% of disposal in non-publishing states (l.4504–4507). DecisionGrade needs three sources (l.4218), so few sites will reach it. Limit prices and λ caps need transfer and rail paths, but l.4448 relies on "state lists and RIMOM" (RIMOM is MRF-centric and there is no free national transfer inventory [verify]); rail is OPEN-MKT-3.
  - Line 3313, "Posted per-facility gates are public only in OH and NC", overstates the gap: many county facilities publish fee schedules.
- **Fix.**
  - Reword l.3999 "every US and Canadian landfill" to "catalogue every; quantify GHGRP reporters and publishing states".
  - Add a county fee-schedule harvest (T1/T3) and a transfer-station inventory task.
  - Check whether Waste Connections' 10-K Item 2 lists per-landfill capacity [verify]. If it does, it is a free member.

**M6. The company still lacks the functions an agent needs to run it end to end.**
- **Claims and insurance** (auto, workers' comp, IBNR): L06b is "unsized" (l.529); l.2235 says "safety is not in the wedge". Overtime and deferred maintenance then carry no accident cost.
- **Treasury:** no debt, revolver, interest-path, refinancing or distribution objects (l.3852), though KA-57 needs a debt balance.
- **Credit and collections** (DSO, bad debt, suspension): only `credit: CreditStateRef` (l.1768).
- **Packaging EPR** is absent, though it changes MRF and municipal revenue in OR, CO, CA, ME, MN, MD and WA.
- **State per-ton disposal fees** are not gate price lines.
- **Fix.** Add sealed claim-frequency and severity processes, with fleet state and fatigue as inputs and the cash going through the fold. Add `DebtInstrument` and `RevolverState`, receivables aging, an EPR `ProcessingFeeContract` counterparty kind, and `GovFeeLine`.

**M7. The time model has no Month clock.**
- Line 1142: `enum Clock { Event, Hour, Day, Week, Quarter, Year }`.
- Billing, the FA close ("monthly site-family summaries", l.1466) and the ticket-month (l.712) are all monthly. The lever table also uses Month and Decade clocks (l.524–546).
- **Fix.** Add `Month`, and either drop Decade from the table or add it to the enum.

**M8. Thesis truth T3 mis-cites its known answer.**
- Line 582: "KA-WST-43 ($26.24/cy at 5 yr vs $22.82 at 40 yr, regular fill)".
- **Evidence.** KA-43 (all four reproduced): 5 yr average $26.24, marginal $22.82; 40 yr $10.67 and $2.14.
- **Fix.** Write "$26.24/cy average at 5 yr vs $10.67 at 40 yr (marginal $22.82 vs $2.14)".

## Low

- **L1. Unit text.**
  - l.1152: "100 st/cy-equivalent at 3,203.69 ft³/st" should read "L0 100 m³/Mg = 3,203.69 ft³/st" (KA-02).
  - l.1103: "25% moisture gives 0.20 of as-received and 0.3333 of dry" should be split into w_dry 0.25 → w_wet 0.20 and w_wet 0.25 → w_dry 0.3333.
  - l.2707 / KA-05 rev 2: 500,000 / 0.5623 is **889,205**, not 889,231. The KA needs â = 0.562284.
  - Bare "Mt"/"kt" at l.519, 2492, 2595, 2935, 4442, 4505 (EPA figures are short tons). l.4441 "Michigan landfilled 22.6 Mt": EGLE has reported cubic yards [verify].
- **L2.** l.2696: "Active ⊇ AtInterimGrade ⊇ AtFinalGrade" makes final-grade zones Active, which contradicts INV-AIR-3 (l.2821). Model status as disjoint states, with containment only between Permitted, Constructed and Active.
- **L3.** KA-29's λ = 36/h case has ρ = 0.90, out of domain under INV-XFER-1 (l.2301), yet GATE-XFER-01 requires it exact. Make it a refusal fixture.
- **L4.** l.2968 sizes with CAA versus inventory sets as "the band". That conflicts with ADR-LFG-01 (l.2954), under which authority sets are never a band. Relabel KA-11 as an authority-envelope screen.
- **L5.** l.3364: "Own tons at $70" reads as a transfer price, against REF-173. State that $70 is the avoided external tip.
- **L6.** l.3547 compares "naive −$0.5M" (one year) with "−$3.0M" (two years); like for like, −$1.0M vs −$3.0M.
- **L7.** The `SitingConstraint` enum (l.4277–4278) omits 40 CFR 258.13 fault areas. Add `FaultArea`.
- **L8.** l.988: "GHGRP oxidation 0.10". Subpart HH has used flux-based Table HH-4 fractions (0 to 0.35) since 2013 [verify].
- **L9.** l.806 "(Appendix K.3)" should be K.5.
- **L10.** l.3822: "$8.0B EV". The deal was C$8.0B [verify]; ADR-CORE-06 requires a currency.

## Areas checked with no material issue

Route economics (KA-22–25), transfer (KA-26–29 apart from L3), MRF/ECS (KA-33, 39), scrap and ReMA grades, veneer and Giroud screens, the leachate balance, FOD/LandGEM and the carbon bound, Subtitle D facts (6-inch cover, < 30 cm head, 30-year post-closure), short-haul HOS, HHI, the wall controls, fleet Weibull/EAC (KA-30/31), and the KA-05/06/17 and ADR-CELL-04 airspace arithmetic (all pass).

## Arithmetic checks (python3)

| Check | Plan | Computed | Result |
|---|---|---|---|
| KA-61 T* at 7% | 13.18 yr; PV $16,400,790 | 13.177; $16,400,790 | PASS |
| KA-61c T* at 4% / 10% | 20.63 / 10.18 | 20.634 / 10.177 | PASS |
| KA-61b at T = 8 / 13 / 20 / 40 | −6.88M / −0.198M / +6.06M / +13.73M | same | PASS |
| KA-62 robust price, AUF 0.40 / 0.35 / 0.45 | $61.78 / $69.89 / $55.47 | 61.779 / 69.890 / 55.470 | PASS (units: H1) |
| KA-71 annuity | a(30, 4%) = 17.292; $4,323,008 | 17.29203; $4,323,008 | PASS |
| KA-72 | $318,095/yr | CRF arithmetic correct; SFF gives $145,174 | FAIL (method; H4) |
| KA-87 correlated expansion | E 6; P(0) 0.16 vs 0.40; P(10) 0.60 | same; keyed at 0.3, the decision flips | PASS |
| KA-49 limit gates and break-even | 56.17 / 53.29 / 48.50 / 44.67; 36.09 min | 56.167 / 53.292 / 48.500 / 44.667; 36.087 | PASS |
| KA-58 cap; E124 contemporaneous | $13.975/cy; +$5,031,250 | same; −$8.47M if special waste bears c_local | PASS (netting: H2) |
| ADR-AIR-05 contemporaneous / lifetime | −$14.35M / +$7.53M | −$14.351M / not reproduced (+7.97M or +8.11M) | PASS / FAIL |
| KA-43 | 26.24, 22.82, 10.67, 2.14 | 26.241, 22.816, 10.665, 2.137 | PASS (T3 text: M8) |
| Units (KA-01/02/66) | µg identities; 711.93 kg/m³; 3,203.69 ft³/st; 11.6845 M st | exact | PASS (l.1152 text: L1) |
| KA-21 / 24 / 37 / 39 | 0.7243…; $6.84 / $3.01; [26.2, 51.8]; +1,006,784,311,400 µg | same; [26.19, 51.78] | PASS |
| KA-32 CNG | $1.7420; −$22,807; +$43,341 | same | PASS (inputs: M3) |
| KA-56 / KA-57 / KA-55 | $8.4515, −$1.818M; 3.5106× / 3.30×; $33.01M | same | PASS |
| D3 RIN range | $21–31/MMBtu | LHV 20.9–31.2; HHV 18.9–28.1 | basis unstated (M1) |
