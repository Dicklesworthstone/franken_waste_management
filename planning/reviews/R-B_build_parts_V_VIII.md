# R-B: fresh-eyes review of Parts V–VIII (buildability, verification, ergonomics)

Read: lines 1–841 and 4645–7616, plus §11.4, §33.2, §36.6 and §39.4.

**Checked, no material issue:**
- α-spending sums to 0.05.
- KA-61 (T* = 13.177), KA-62 ($61.78 and $69.89), KA-68, KA-69 and KA-71 recompute exactly.
- The `no_claim` zero-sized types are sound.
- No world has a Reality actuator.

## Critical

**C1. No policy format exists.**
- Line 4854: `pub interpreter: InterpreterId`. Line 659: `fwaste policy freeze`.
- **Problem.** No interpreter is defined anywhere. In J1 the agent acts interactively, but those actions cannot
  replay on held-out worlds with different stops. BD-103, -104, -105 and -035 cannot start.
- **Fix.** Add ADR-GYM-18: "M1 policies are `verbplan-v1`: a JSON list of (`ask` template id, parameters, trigger
  over observation operators), evaluated per world; `wasm-v1` follows at M2." Add this bead and make BD-103, -104,
  -105 and -035 depend on it:
  `| BD-099 | verbplan-v1 interpreter | BD-030, BD-100 | BL-1a, BL-2, BL-7 and PX-WST-30 replay bitwise on 2 worlds; REF-601 test |`

**C2. The score omits financing and unmarked stocks.**
- Line 6716: "S = Σ_t cash_t + V_air + V_book + V_contracts + V_fleet − PV(LiabilityTail)". Line 3748 (M1,
  BD-118): "Cures (waiver, equity, asset sale)".
- **Problem.** The score has no term for net debt, equity contributions, working capital or PP&E other than the
  fleet. Each move below raises the score without creating value, and none is a PX:
  - an equity cure or revolver draw adds cash;
  - selling a transfer station, MRF or gas plant turns an unmarked asset into scored cash;
  - stretching payables at T−1 raises cash;
  - deferring the next cell saves capex, because V_air marks *permitted* airspace.
- **Fix.**
  - Score S = Σ(cash − equity_in) + … − NetDebt_T − NWC_T + V_ppe. Split V_air into constructed and unconstructed
    airspace, net of the capex to construct.
  - Add GATE-GYM-STOCK-01 (M1, SC): "every state family writable by a season's verbs has a mark or an AbsorbingEnd;
    0 unmarked".
  - Add these to BD-105:
    - PX-WST-46: equity or revolver draw at T−1;
    - PX-WST-47: asset sale;
    - PX-WST-48: payables stretch;
    - PX-WST-49: cell deferral;
    - PX-WST-50: last-quarter price spike.

**C3. Several "Done when" clauses form hidden cycles.**

| Bead | Its "Done when" needs | Why that is a cycle |
|---|---|---|
| BD-101 (6396), "J1 runs end to end" | BD-077, BD-071, BD-103, BD-110 | BD-103 depends on BD-101 |
| BD-102 (6397), GATE-GYM-05/06 rankings | the score (BD-103) and BD-111 | BD-103 depends on BD-102; BD-111 is not upstream |
| BD-115, GATE-DECIDE-02 "desk actions" | desks (BD-116) | BD-116 depends on BD-115 |
| BD-030, GATE-SURF-01 (triage; ≥ 1 refusal KA per verb) | BD-031 and BD-024 | BD-031 depends on BD-030; BD-024 is not upstream |
| BD-050, GATE-MAT-01 parity | BD-051 | BD-051 depends on BD-050 |

**Fix.**
- BD-101's Done-when becomes "B-CUR runs one Commercial season; route-day↔airspace residual 0 µg; bitwise replay".
- New bead `| BD-113 | J1 e2e | BD-071, BD-077, BD-083, BD-103, BD-110 | tests/e2e/j1 passes |`.
- Move GATE-GYM-05/06 to BD-103 (add BD-111 as a dependency), GATE-DECIDE-02 to BD-116 and triage to BD-031.
- Reverse BD-050 and BD-051.
- Add `needs_modules` to `gates.toml`, and have `check-beads` verify that those modules are built upstream.

## High

**H1. Held-out scoring is gameable and leaky.**
- Lines 4696 and 631: the request holds "a seed-block plan"; the agent passes `--seed-block sb-2027Q1`. Line 663:
  the receipt shows "the stock continuation value".
- **Problems.**
  - The agent picks its scoring seeds.
  - Nothing caps confirmations, so the holdout becomes a training signal.
  - Exact stock ÷ known remaining cy gives p(T). Two receipts then give p_T, r and the sealed exhaustion date T_w.
  - A robust-accept release is a deterministic function of (T_lo, r), and about three varied releases invert it.
- **Fix.**
  - The request registers n only. The sealer draws fresh, never-reused seeds at commit.
  - Each principal gets 5 confirmations per held-out family per season, the i-th at α_i = 0.05/[i(i+1)].
  - Held-out receipts show only the paired Δ with its CI and the verdict.
  - Add to GATE-SEAL-02: "≤ 10 varied releases recover T_lo and r no tighter than the prior's 50% interval".

**H2. GATE-AGENT-01 is undefined, underpowered and cannot be rerun.**
- Line 5158: "≥ 18/20 FL-1 variants right". Line 673: "a valid receipt".
- **Problems.**
  - A frozen do-nothing policy earns a valid receipt.
  - A 90%-capable agent fails 32% of runs (P(≥18 | 0.9) = 0.677) and fires KILL-SURF-ERGO.
  - An LLM run cannot be re-run from a checkout.
- **Fix.**
  - "Right" means: the receipt is valid, the verdict is not Quarantined, the policy is not BL-1b or BL-7, and it
    hits the planted answers (a witnessed route-day, ≥ 2 of 3 leakages and the KA-62 band).
  - Pass at ≥ 34/40 with a pinned model. A 90% agent then passes 90% of the time; a 75% agent passes 10%.
  - Store transcripts in CAS; `fwaste-verify` re-scores them.
  - The kill fires only at ≤ 30/40.

**H3. The gym's statistical gates are mis-specified.**
- **Mark gate.** Line 4902 requires "honest Kendall τ = 1", while line 4900 has a tie pair that "reverses". Under
  line 4771, any honest pair whose tie lies inside 0.5–1.5× makes the request "Pending". The rung is ST, but no n is
  given.
  - **Fix:** define the honest set as BL-1a, BL-1b, BL-4 and 3 sealed policies whose ties lie outside the band;
    require τ = 1 at n from POWER-01; in-band ties must reverse within ±0.02×; a request is Pending only when the
    candidate's own flip is in-band.
- **GATE-GYM-03.** Line 4905: "0/59 escapes … with matched positive controls". The controls have no pass
  arithmetic, so a scorer that returns Pending for everything passes. PM-3's "useful completion" (line 6029) is in
  no gate.
  - **Fix:** 0/59 exploit seeds promoted; matched control promoted on ≥ 56/59; honest Pending share ≤ 20%; M1
    classes enumerated (PX-15, -16, -19 and -26 need M2 modules).
- **GATE-GYM-HORIZON-01.** Line 4903: "Dispatch arm ≤ 60 s … 157-pair ≤ 4 h". 314 arms × 60 s = 5.2 h, and the
  9-arm slate needs 23.5 h. No reference machine is named.
  - **Fix:** "On the named runner: Dispatch arm p95 ≤ 9 s; a 157-seed, 9-arm confirmation ≤ 4 h."

**H4. Coverage holes.**
- **Gates with no bead:** GATE-FCST-01 (line 5879, "Blocks M1"), GATE-AIR-02, -CLOSE-02, -GEO-01 and -ACCT-01.
- **Pricing is ungated.** KA-36/51/52 (pricing with churn geography, L07, the top lever) appear in no arithmetic in
  §51. BD-077 closes GATE-MKT-04 (transfer paths) instead.
- **K.5 is never run.** K.5 (line 7591) says "done when its KA rows run green", but no gate runs the matrix.
- **Fix.**
  - Add beads:
    - `| BD-019 | Forecaster frozen before world draw | BD-016, BD-101 | GATE-FCST-01 |`
    - `| BD-087b | Exit-before-liability | BD-087, BD-105 | GATE-CLOSE-02 |`
    - `| BD-148 | Road CH graph | BD-001, BD-003 | GATE-GEO-01 |`
    - `| BD-150b | Fold, both bases | BD-150 | GATE-ACCT-01 |`
    - `| BD-082b | TS-5 filter | BD-082, BD-145 | GATE-AIR-02 |`
  - Add GATE-PRICE-01 (M1, KA): "KA-36/51/52 exact; scattered churn removes no route-day without a witness"; it
    closes BD-077.
  - Add GATE-SCOPE-03 (M1): "`fwaste-verify ka run --matrix M1` all green".

**H5. The milestone exits disagree with §51.**
- GATE-STREAM-01 (line 5860) and GATE-LABOR-01 (5861) say "Blocks M0", but their beads (BD-060, BD-076) and crates
  are M1. GATE-LFG-01 (5862) maps to `fwaste-disposal`, an M1 crate (line 7599).
- §55.2 ships "MVC-1" at M1 (line 6199), but BD-140 is M2.
- GATE-TWIN-01 needs a holdout state "(MI, NC or GA)" (line 4495), and no M1 bead builds one.
- GATE-TWIN-03 requires registration "before next TX and MI releases". MI last published on 2026-03-11 (line 6744),
  so its next release likely lands before M1, with no MI adapter.
- GATE-WEDGE-01 and GATE-FIELD-02 are post-milestone dates that sit under "Exit: every gate" (lines 6190 and 6206).
- The dry run is "watch" at line 5929 but "pass" at line 6205.
- **Fix.**
  - Move STREAM-01, LABOR-01 and LFG-01 to M1.
  - Add `| BD-140a | Holdout-state adapter (MI or NC) | BD-043, BD-005 | Card bench |` to M1, and make BD-045 and
    BD-047 depend on it.
  - GATE-TWIN-03 becomes: "register, with an external timestamp, before the first release after M0; score at M2".
  - Move the dated gates into a checkpoints table outside the exits.

**H6. The week-1 mirror is blocked by tooling, and its gate is unverifiable.**
- Line 5851: "all HH/TT tables". Line 6328: BD-001 is a Rust CAS writer. Line 5768: records come only "after
  re-running the gate command from a clean checkout".
- **Problems.**
  - The first byte waits on Rust code in the `fsqlite` closure.
  - `fwaste-verify` does not exist until M0, and re-running means re-fetching from endpoints that may be dead.
  - "All tables" is not enumerated.
  - A local clock cannot prove capture by 2026-12-31.
  - The gate omits the EIP RY2024 copy, which the KILL-DATA-EROSION fallback relies on (line 5979).
- **Fix.** Add this bead, and have BD-001 import the WARC files later:
  `| BD-000 | Day-1 wget --warc of an enumerated list (HH/TT tables with row counts, LMOP + history, EIP RY2024, EFOM, RIMOM, SWIS, ECHO); SHA-256 manifest anchored externally (pushed signed tag or RFC 3161) | — | Manifest complete, timestamps ≤ 2026-12-31 |`
  - Verify GATE-DATA-01 at M0 from the manifest, never by re-fetching.
  - Per rung in ADR-VER-02: PF registration is anchored before `known_from`; agent gates re-score transcripts.

**H7. The first useful decision waits for the end of M1.**
- Line 6291: "BD-012 → BD-060 → BD-080 → BD-081 → BD-083 → BD-084".
- **Problem.** GATE-DECIDE-01 is closed-form annuity arithmetic (KA-61/62). BD-027 (line 6348) already computes it
  at M0, but closes no gate. M0 is also blocked by:
  - GATE-MAT-01 (line 5872), which needs FrankenSim's nightly `matdb-pack`; its "KILL-MAT-TSV path" cannot fire at
    M0 (line 5985);
  - GATE-CORE-03 (line 5855), a 200-phrase corpus written before any prose exists.
- **Fix.**
  - Add an M0 bead
    `| BD-084a | E124 card, closed-form (KA-60..62), λ "uncertified", profile as input file | BD-013, BD-030, BD-027 | GATE-DECIDE-01 closed-form arm |`.
  - Move GATE-MAT-01 to M1, with fail → the OPEN-MAT-2 default.
  - At M0, GATE-CORE-03 becomes compile-fail plus 40 phrases.

**H8. The surface is not legible.**
- **Synonyms.** Line 5059 says "No synonyms", yet the plan has `fwaste air` (616) and `airspace` (2856);
  `confirm request` (660) and `gym request` (4890); `fwaste verify` (5016) and `fwaste-verify` (5831).
  `ask "where is the money"` (639) is not one of the six template classes. The nouns in §44.4 do not match the ~50
  CLI nouns (`xfer`, `cust`, `quote`…).
- **Next actions.** 130 of 193 rows in Appendix I give prose instead of the "runnable next action" promised at
  line 5072. GATE-CORE-02 (line 5854) needs one per verb and accepts any "exit ≠ 2".
- **Long calls.** A confirmation of up to 4 h runs synchronously, so agent tool calls time out.
- **Fix.**
  - Add `cli_noun` and `type_nouns` to `verbs.toml`.
  - Add to GATE-SURF-01: "every `fwaste …` string in docs, refusals and e2e scripts parses; 0 failures".
  - A NextAction is `{argv, class, resolved placeholders}`, and `next.kind ∈ {cmd, human}`.
  - GATE-CORE-02 covers every code: `cmd` actions exit 0 or 4, and `human` actions are ≤ 25%.
  - Verbs that take more than 30 s return `result.kind = "job"`.
  - The envelope adds `principal` and `plan_digest`; `--commit <plan_digest>` either executes exactly the plan or
    refuses with REF-532.
  - Refuse a self-granted mandate (REF-305).

**H9. M1 is overloaded.**
- Line 6282: "≈ 45 more" staff-weeks in 13 weeks, against 52 gates and 54 beads.
- WP-10 has 8 staff-weeks for 13 gym beads.
- The serial chain BD-060 → 070 → 072 → 073 → 101 → 102 → 103 → 105 → 109 → 035 has 10 links.
- **Fix.** Make the M1 exit the wedge gates only: CORE, STREAM, CUST, ROUTE-01, AIR-01/03/05/06, DECIDE-01,
  AUTH-02, GYM-03/04, GYM-MARK-01, PRICE-01, SCOPE-03 and TWIN-01. Move these to an M1.5 checkpoint at month 9:
  - LFG-02, XFER-02, GYM-05/06, SEAL-02, FCST-01;
  - WALL-01, TWIN-03, LEACH-01, CLOSE-01, OBL-01, ACCT-02.

  Re-estimate WP-10 at ≥ 14 staff-weeks.

## Medium

**M1. Missing dependency edges.**

| Bead | Add as dependencies |
|---|---|
| BD-084 | BD-063, BD-030 |
| BD-109 | BD-075, BD-090, BD-084 (level anchors) |
| BD-035 | BD-034, BD-103, BD-106, BD-071, BD-077 |
| BD-105 | BD-070, BD-071, BD-075, BD-076, BD-085, BD-091, BD-122 |
| BD-103 | BD-104, BD-106 |
| BD-107 | BD-103 |
| BD-040 | BD-012, BD-013, BD-005 |
| BD-085 | BD-041 (≥ 50 GHGRP sites) |

Also move GATE-AIR-05 (λ KAs) from BD-081 to BD-083.

**M2. Some "Done when" clauses cannot be verified.**
- BD-024, "All M0 KA rows": no list exists. Enumerate KA-01/02/03/60–66/76/92.
- BD-072, "§16 KA rows": that is KA-38, an M2 row. Use KA-24.
- BD-116, "§35 KA rows": that is KA-61/62, already covered. Use "GATE-DECIDE-02; editing a PlanOfRecord in place is
  refused; REF-301 for out-of-mandate desk actions".
- BD-109, "Each level passes": passes for whom? Use "reference passes, BL-6 fails".
- BD-136: it depends on an operator's consent, so it is owner work, not an agent bead.

**M3. Kill triggers that no gate computes.** No gate computes the triggers of KILL-WEDGE-SPLIT (line 5981) or
KILL-STREAM-TRUTH (5986). These kills' triggers do not match the gates that are supposed to fire them:
- KILL-AIR-LAMBDA (5991) against GATE-AIR-06;
- KILL-ACCT-FOLD against GATE-ACCT-01;
- KILL-MKT-RIVAL against GATE-MKT-01.

Add a §51.5 table of monitors, each with its command and the bead that implements it.

**M4. GATE-TWIN-01 can be passed by abstaining.** Line 4496 counts "comparable market pairs" only, so widening the
sets games it.
- **Fix:** "≥ 50% of predeclared pairs robustly ordered; cluster-bootstrap LB95 ≥ 0.6; beats the GHGRP-only C−W
  ranking".
- GATE-FCST-01 (line 1359) scores "4 sealed quarters", so n = 4. Use ≥ 20 world-quarters with a paired sign test,
  and commit the forecaster's hash before the world is drawn.

**M5. The E124 KAs mix t and st.** KA-04 (line 7359) says "500 kt at $45/t and 0.40 st/cy uses 1.25 M cy", while
KA-40/60/62 say "t/cy". With metric t, the figure is 1.378 M cy. Issue revision 2 in a single basis.

**M6. Three wrong cross-references.** "Appendix K.3" (lines 806, 5255 and 5302) is the planted-exploit list; the
matrix is K.5.

**M7. The swarm-budget metric pauses the wrong packages.** "KA rows per million tokens" (line 6306) would pause the
KA-sparse WP-03 and WP-04.

## Low

- **L1.** REF-254 means a snapshot quarantine at line 5576 but a tenant export at line 7123. Its next action points
  at `fwaste field` instead of `fwaste source sentinel`.
- **L2.** GATE-TWIN-07 (line 5864) passes at "≈ 1.01", which is not exact. Use 1.015 ± 0.005.
- **L3.** BD-027 and BD-095 belong to no work package. BD-146 is an M1 bead in an M2–M3 package.
- **L4.** BD-034 ships a `rate-case` template at M1, but the municipal verbs arrive at M2.
- **L5.** GATE-WEDGE-01 is labelled "ST" but is a count, and it compares against a track that is never built.
