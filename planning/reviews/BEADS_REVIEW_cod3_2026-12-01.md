# FrankenWaste Beads review

Reviewed all 15 sampled records with `br show` in JSONL-only mode, including their acceptance criteria, against the v1.2 plan. Dependency paths use the exported `blocks` edges. Bead line numbers refer to the exported description.

- Plan SHA-256 `660444fa30695a170f3ee041d7d2bdb05afacec0f6865e21128663d58ee1adba`
- Beads export SHA-256 `1da6b801d03b15d7cac41af2ccea9e6f0a58b247c7817179edf6fb81f8e55171`

## Findings by bead

### BD-013 (fw-ddb.6)

- **Blocker.** The gate must run `xtask check-envelopes` over the KA corpus (bead 40–49, plan 1226–1231). BD-024 owns that executable corpus (plan 7891). BD-013 reaches three blocking ancestors through BD-012 and has four additional closure prerequisites at bead 12. Neither route reaches BD-024. A reduced or hand-built corpus would leave the required coverage unproven.
- **Major.** Bead 136–146 omits the behavior of G-CLAIM-1. A point request for a set-only quantity must return the set with REF-230, and a caller explicitly requesting a member by method is exempt (plan 1200–1201). A test of the exit code alone (bead 308) can miss both requirements. BD-013 and BD-042 also both claim REF-904 implementation. The plan assigns the twin compiler and the empty-set fixture KA-64c to BD-042 (7903, 9777), so the bead needs to distinguish core contradiction construction from the twin refusal.

### BD-026 (fw-zjh.12)

- **Major.** The April 11 review requires executable paths and an uncertainty contract for the four decisions (plan 928–944, 7603). Its tests only verify that the decision record resolves its artifact references (bead 151–154). A record citing inputs and hand-entered scores can pass those checks. BD-025 supplies a KA matrix and a thin E124 trace (plan 7892–7893). The marginal-stop witness, lift ledger and conditional limit-price module are assigned to BD-073, BD-071 and BD-123 (plan 7927–7929, 7977), outside BD-026’s dependency closure. Specify the executable comparisons, expected evidence for the error budgets and the pre-review providers. The copied journal and crash suite at bead 81–145 does not supply those comparisons.

### BD-040b (fw-b2k.1)

- **Blocker.** The plan assigns the M0 rights arm to BD-003 and the M1 identity work to BD-040b, which depends on BD-003 (7867, 7901). Both acceptance lists demand the combined identity-and-rights result, both run bare `gate GATE-TWIN-09`, and both scripts live in `tests/e2e/gate-twin-09/` (BD-040b 46–54, 223–224 and BD-003 243–244). An M0 record can either cover rights alone and fall short of its stated acceptance, or require identity from its own dependent. Register independently selectable receipts for the two arms.

### BD-051 (fw-v91.2)

- **Blocker.** The parity test requires valid `WasteMaterialBundle` binding and mutation refusals (bead 67–79, 252–261, plan 6725–6728). BD-055 owns binding and REF-513 (plan 7909) and is absent from BD-051’s transitive prerequisites. BD-050 supplies W0 packs and sidecar only (7906). The gate also needs a real food-waste card, while the plan puts the organics property family in W2 and BD-054 owns W2–W4 (plan 6642, 6729–6730, 7994). Name an M1 food-waste pilot fixture and its owner, or align the stage.
- **Blocker.** Bead 65 allows closure with “No parity claims” on a failed cap, yet bead 8 and the acceptance field still require passing the zero-skew monitor and closing OPEN-MAT-2. A skew-caused cap failure satisfies neither condition. M1 hard-blocks on BD-051, and M2 reaches it through BD-053. The cap fallback at plan 6720–6721, 6742–6743 and 7103–7106 needs an explicit closure path for skew.

### BD-084 (fw-4pa.6)

- **Blocker.** The closed-form and λ-certified arms have distinct owners and deadlines (plan 4838–4840, 7894, 7939), but BD-084a and BD-084 share the directory and bare `gate GATE-DECIDE-01` selector (BD-084 294–295, BD-084a 253–254). The M0 prerequisite cannot honestly certify both arms. The M1 bead also lacks a test that the quote actually consumes a certified λ input. Everything in its pass line is reproducible by the closed-form bead. The J2 cap-change fixture (plan 790–799) gives a concrete discriminator. The multi-resource and finite-change rules governing that path are at 3218–3248.
- **Major.** Bead 287 demands exact string equality from unrounded inputs except where outputs are explicitly marked rounded. The cited KA rows do not mark their displayed precision (bead 185–188, plan 9768–9772). Recomputing D.6 gives annuity factor 4.1001974359…, PV $16,400,789.74379… and T* 13.1771766869…. The printed answers agree at their stated digits, which is the plan’s KA convention (7024, 8834–8842). Match at that precision and test full-precision behavior independently.
- **Minor.** Bead 161–162 and 289 assign the E124 quote the duplicate-lift refusal as implementation work. BD-071 owns the lift ledger and the double-claim fixture (plan 2201–2202, 7927, 8707). It is absent from the quote’s dependency closure.

### BD-115b (fw-jjw.2)

- **Blocker.** The mandatory storm e2e must establish that refusing remediation scores worse than the best feasible recovery (bead 40–43, 169). BD-103 owns the real scorer (plan 7953) and is outside this dependency closure. BD-112b, which applies the honest incident path to scoring, is a successor (8003). The admission fixture needs a named scoring dependency or a separately scoped scorer integration test.
- **Major.** The bead names feasible emergency actions and deadlines but omits the recovery ordering that decides among them. ADR-OBL-06 requires life safety and containment, then legal duties, then service, then cost. It also retains the existing breach and liability through no-op or abandonment (plan 3921–3929). The quoted storm fixture alone could pass a cash-only recovery policy.

### BD-119b (fw-kbq.23)

- **Blocker.** Bead 199 requires every planted exploit and its matched positive control before closure. The plan puts that suite in BD-105 and the incident drills in BD-112, and explicitly defers four exploit classes to M2 (plan 6029–6037, 7956, 8002). Neither provider is an ancestor. This bead owns the independent exact references OR-WST-06–08. BD-103b consumes those references to compare the actual scorer through the M1.5 arm (7952–7954). The standalone oracle evidence should be verifiable before that consumer runs.
- **Major.** Bead 76–96 requires 7% real reruns but leaves cash-flow dates unspecified for OR-WST-07 and OR-WST-08. Appendix K.6 repeats this defect (9989–9992, 10020–10030). Before/after the build deadline establishes information order, and two days establishes incident duration. Neither pins the timing of the survey, stockout, recovery or closure cash flows relative to the valuation date. Exact discounted answers require those dates under plan 5780–5787.

### BD-136a (fw-h0p.1)

- **Blocker.** The generic acceptance requires the entire FIELD-02 result and the bare gate invocation (bead 42–48, 207–210), including the M1 JoinReport. BD-136 owns that checkpoint and blocks on BD-136a (plan 7911, 7980). Give the January request and April receipt their own checked records, independent of the report.
- **Major.** The January 15 checkpoint precedes M0 (plan 7601–7603). Bead 10–12 requires runner and verifier closure without the pre-tool signed-record route allowed by ADR-VER-05 (7082–7085). The owner test also only verifies existence and sign-off of a request, response or checkpoint. It needs to verify separately the request date and the consented, minimized sample’s arrival and evidence of real multiplicities (4387–4397, 7346–7351).

### BD-140a (fw-2an.9)

- **Major.** The bead gives neither dated source contract. Appendix E identifies MI’s `mi.rswl` FY2025 capacity tables and facility/EGLE year distinction, and NC’s `nc.swar` FY24–25 permitted/constructed capacity and survey-date fields (plan 8929–8931). The F3 holdout is dated and declared before data (5430–5437). Bead 8, 44–54 and 217–222 could pass on an arbitrary table snapshot with no MI- or NC-specific dialect assertion or holdout cut. BD-140 also claims both state adapters and their dialect fixtures (8011), with no path to BD-140a and no reuse criterion.

### BD-147 (fw-b2k.10)

- **Major.** Dating a decree and refusing REF-402 can pass without ingesting an SEC event or producing a positive legal-market read (bead 8, 163–167). The missing scope is the pinned SEC/DOJ series and release rights (plan 6793, 8935–8936), the separate valid/known dates (4945–4951), and `fwaste market legal --decree <id>` (5417–5426). The plan assigns full MVC-1 to BD-140 (6793), which BD-147 does not reach. Add positive dated SEC and DOJ fixtures and a positive decree lookup. The unrelated twin-capacity design in bead 91–152 supplies none of those. REF-402 is also assigned to BD-047, with neither bead depending on the other. Clarify the shared guard and its test ownership.

### BD-155 (fw-zjh.13)

- **Blocker.** The M1.5 gate requires the real fallback and a positive task per available capability (plan 7421–7424). The wedge-split path must use the recorded runner-up (7400–7402), yet BD-155 cannot reach BD-026 or the BD-084 E124 product card. Its accounting-fold positive task is GATE-ACCT-02 (7444), which is owned by BD-118 (7973) and is also outside that closure. A pass must exercise those implementations or explicitly bind the appropriate stored witnesses. An MI positive ranking is another unsupported assumption when the only M1 holdout may be NC (5434, 7445, 7967).
- **Major.** Bead 68–91 copies the output matrix but omits most activation predicates and owners. For example, stream truth trips at more than twice gym CPU, the fold at more than 10%, and λ only when its interval flips more than half the specified twin-world cards (plan 7357–7360, 7379, 7384, 7388). A planted generic failure can withdraw the right claims while exercising the wrong trigger. The copied ledger mechanics at bead 113–177 do not fill this gap.

### BD-161 (fw-zde.2)

- **Major.** The five views require real triage, DecisionCard, lift, twin-market and gym-receipt envelopes (bead 86–88, plan 6264–6265). BD-030 supplies the registry only. BD-031, BD-084, BD-071, BD-121 and BD-103 are all outside the blocking closure (plan 7896–7897, 7927, 7939, 7953, 7975). Bead 211 only asks to drive real verbs. It should exercise the TUI’s five render paths and read-only dispatch.
- **Major.** The bead requires typed next actions with `kind` and `argv` (62–63), but its JSON example and Rust type consume `cmd` and `why` (140, 173). The plan carries both shapes (6247–6248, 6286, 6320). Pin the actual generated wire contract for the read-only renderer and test command and human actions. The copied MCP and commit requirements at bead 59–61, 81–84 and 193–195 obscure that contract.

### BD-174 (fw-xp2.5)

- **Major.** Bead 74–79 and 93 require implementing and exercising REF-712 and REF-713. These belong to the M3 capacity-rights and resilience gates, with implementation owned by BD-184 and BD-176 (plan 8195–8215, 8481–8490, 8555–8556). Neither is an ancestor. The M2 invalidation gate owns REF-915 (8508–8512).
- **Major.** The bead promises explicit `IdentityRelation` invalidation (62–63, plan 8505–8506) but lacks a path to BD-040b, which supplies the typed relations. It also omits the contradiction-procurement ingress. ADR-TWIN-16 requires each task’s resolving evidence to feed this graph (plan 5166–5176). The capacity and no-change fixtures could pass with neither ingress wired.

### MILESTONE-M2 (fw-tib2)

- **Blocker.** The live path `MILESTONE-M2 → BD-138 → BD-136 → BD-136a` makes the real sample a prerequisite for the synthetic shared-truck exit gate. GATE-FIELD-04 requires synthetic inputs (plan 4481–4483, 7308, 8010). If consent never arrives, plan 4398–4400 and 7663–7665 defer real FL-1 Shadow and retain synthetic/public scope. The graph instead blocks the M2 exit on the external sample. Keep the synthetic gate runnable under the approved fallback.
- **Major.** The cap list gives arithmetic but drops each gate’s on-fail action (bead 43–62), even though closure asks for the action. For example, GATE-GEO-01 falls back to CA-only travel, GATE-MCP-01 withholds MCP, GATE-MAT-02 keeps packs local and GATE-IMPACT-01 allows manual rerun only (plan 7279, 7299–7300, 7316). The acceptance field also says “a GateRecord or a recorded kill fallback,” while bead 99 requires a failed record **with** its disposition. A kill note alone should not meet the closure evidence rule (7346, 7723–7724).

### WP-18 (fw-h0p)

- **Major.** The epic’s only closure rule requires both children to close (bead 10–14). It gives no disposition for a verified no-sample outcome, although plan 4398–4400 and 4478–4480 define that result and its scope change. It also omits the first useful decision result required on the success route (4395–4397). BD-136 repeats this in background prose, but its gate and acceptance require only the JoinReport and data contract. Assign the result explicitly and record the monitor outcome when the prerequisite sample is unavailable.

## Recurring generator defects

The gate matcher preserves the aggregate gate text and bare selector when closure clauses name different arms or checkpoints. The three verified examples are TWIN-09, DECIDE-01 and FIELD-02. The existing distinct GYM-04 arm selectors show that the generator can represent independent receipts.

The test template assigns the whole planted-exploit suite whenever an oracle reference matches (gen.py 1214–1216). Broad section matching also pulls §13 crash suites into the wedge and kill records and promotes M3 contextual refusals into BD-174 implementation tests. Restrict mandatory tests and dependency assertions to the bead’s actual deliverable.
