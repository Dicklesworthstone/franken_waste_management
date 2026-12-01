<!-- BD-152 filing record (plan §49.4)
Issue: https://github.com/Dicklesworthstone/franken_accounting/issues/19
GitHub issue ID: 6713356006
Filed by: Dicklesworthstone
Filed at: 2026-12-01T05:35:14Z
Body SHA-256: cea625feb01644b508bd031f2eb04bf9934ff135ee67c8460cb5799a93a86952
The text below is the issue body as filed. GitHub metadata documents the filing; owner sign-off on this record and an independently verified GateRecord remain pending.
-->

FrankenWaste (https://github.com/Dicklesworthstone/franken_waste_management) is a waste-enterprise simulator and gym that will keep its books in franken_accounting. It calls FA only as a pinned out-of-process Worker (`fa --json`). Its plan (§49.4) lists 18 things it needs from FA. This issue files them together as one ask set, so they can be deduplicated against the other suite projects' asks rather than arriving one at a time.

Each ask has an interim workaround in FrankenWaste, so none of them blocks it today. Priorities are the plan's (P0 highest); where a P0 applies only in one setting (real books, full scale, scrap), the setting is named.

Cross-references, so overlapping asks can be handled once:
- **FD-FA-nn**: franken_mining's FA asks (its plan, §F.2).
- **UA-FA-n**: franken_aggregates' plan asks (§39.8).
- **UA-AGG-n**: franken_aggregates' research memo R4 (§ upstream asks).
- **#n**: existing issues in this repository.

As far as I can tell, none of the mining or aggregates asks has been filed here yet.

| ID | Ask | Pri | FrankenWaste interim | Overlaps |
|---|---|---|---|---|
| UA-FA-WM-01 | Units TON (short), TONNE, YD3, M3, MMBTU, single-sided RIN and LCFS_CREDIT, with exact conversion laws; **no ton↔yd³ law** (density is site-specific, so it is a measured claim, never a constant) | P1 (P0 for scrap) | Money legs only; quantities in workpapers | FD-FA-01, UA-FA-1, UA-AGG-1, #10 (MMBTU, RIN and LCFS_CREDIT are new) |
| UA-FA-WM-02 | Units-of-consumption schedule with a variable denominator (landfill airspace is re-surveyed) and an estimate-change lifecycle | P1 | Pack-computed `Adjusting` / `EstimateChange` entries | FD-FA-09, UA-FA-5, UA-AGG-7 (the variable denominator is new) |
| UA-FA-WM-03 | ARO/provision layer *contract*: FA validates the layers (no estimation in FA) | P2 | Pack layer ledger | none (mining computes AROs in its pack) |
| UA-FA-WM-04 | Custom dimension kinds: site, cell, route, contract, vintage | P1 | `region` / `project` encoding | FD-FA-03, UA-FA-7, UA-AGG-9 |
| UA-FA-WM-05 | Registered dimensions accepted in external-feed rows | P0 | `PostEntry` summaries | UA-FA-2, UA-AGG-2 |
| UA-FA-WM-06 | Posted eliminations; cross-book consolidation with USD/CAD translation and CTA | P0 | Per-book consolidation plus translation in the pack | FD-FA-02, UA-FA-3, UA-AGG-3, #8, #9 (#9 excludes FX and CTA) |
| UA-FA-WM-07 | Reason codes as registry data (`Sec468ClosingCosts`, `LandfillDepletionBasis`, `AROTiming`, `Credit45Z`, `IFRSProvisionRate`, …) | P1 | Nearest code plus memo | FD-FA-10, UA-FA-5, UA-AGG-6 |
| UA-FA-WM-08 | `Recognize` multi-period release | P1 | Pack-scheduled `Adjusting` | UA-FA-5, UA-AGG-10 |
| UA-FA-WM-09 | CloseRun cap above 16 tasks | P1 | Split runs | UA-AGG-12, FD-FA-12, UA-FA-7 |
| UA-FA-WM-10 | Document kinds: ScaleTicketRegister, AirspaceSurvey, EngineeringCostEstimate, Permit, FinancialAssurance, FranchiseAgreement, HostCommunityAgreement, ActuarialReport, EmtsRinStatement, LcfsCreditStatement, CommodityIndex | P1 | `Workpaper` / `Contract` / `Rate` plus tags | FD-FA-08, UA-FA-7, UA-AGG-8 (ScaleTicketRegister and Permit shared) |
| UA-FA-WM-11 | Instrument kinds SuretyBond, LetterOfCredit, TrustFund, Permit, and their roles | P2 | FrankenWaste-side register | adjacent to FD-FA-09 (same `InstrumentKind` extension point) |
| UA-FA-WM-12 | Non-currency `Rate` documents; a commodity remeasurement law | P1 | Price decks held in FrankenWaste | FD-FA-06 |
| UA-FA-WM-13 | Custom REA event kinds; quantity × rate inputs | P2 | Events stay in FrankenWaste | FD-FA-04, FD-FA-05 |
| UA-FA-WM-14 | Authenticated segregation of duties and a delegated reviewer | P0 for Reality | Gym referee; a human in Shadow | FD-FA-14, UA-FA-4, UA-AGG-4 |
| UA-FA-WM-15 | Post cost flat in book size, with stated SLOs | P0 at scale | ≤ 300 publications per book-month | FD-FA-16, UA-FA-4, UA-AGG-5 |
| UA-FA-WM-16 | Rotation-safe lookup of a committed entry by its idempotency key | P0 | Treat the outcome as `Unknown`, then reconcile by reading | UA-FA-6, UA-AGG-11 |
| UA-FA-WM-17 | `PostBatch` with external-feed members | P1 | Per-entry posting | FD-FA-15, UA-AGG-15, UA-FA-7, adjacent to #12 |
| UA-FA-WM-18 | One reachable release commit, with published binary digests | P0 | Pin an explicit commit | #5; franken_aggregates OPEN-PROG-3 |

**What FrankenWaste will not ask FA to do.** It will not ask FA to estimate anything: landfill airspace, closure and post-closure cost, gas yields and RIN generation are all computed in FrankenWaste, and FA records, validates and closes them. FrankenWaste also never links FA in-process in v1; it only crosses the Worker boundary.

Source: FrankenWaste plan v1.2, §49.4 and §49 ("What it owns"), in `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md` in the repository above (bead BD-152).
