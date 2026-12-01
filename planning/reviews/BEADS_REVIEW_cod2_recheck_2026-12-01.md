# FrankenWaste Beads recheck

Read the 16 requested descriptions with `br show` against the local export. Plan lines below refer to the revised `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`.

- Plan SHA-256 `956832e6069a3dafe0d669b8b3db775aadfa72e9315634d7170dbd37ed73411b`
- Beads export SHA-256 `4b5530abf7f40d957ff3a22b03c7cd1e30bf6d05da44ab94abbeea230c94b387`

## Earlier findings

| Bead | Disposition |
|---|---|
| BD-000 | **RESOLVED** for bootstrap closure. The pre-close failure records the kill and GATE-KILL-01 runs the production drill later (bead 218–220). **PARTLY** for the inventory and noise. The note adds source access hints, alternate sources and an anchored inventory, and drops the full identity ADRs. It still gives no pinned queries or per-table/year counts, and copies the identity design in §36.4 (bead 140–141, 159–205, 214–215). |
| BD-010 | **RESOLVED** for bootstrap closure. The note explicitly allows the bootstrap check before dsr registration and defers the production kill drill (bead 87, 155–157). **PARTLY** for test scope. The note adds the closure rules and targeted rejection fixtures. Generic lost-ACK, killed-worker and partial-write tests remain under required tests (bead 152). |
| BD-012 | **RESOLVED** for pre-CLI evidence. The direct suite now names `cargo test -p fwaste-core units::` and defers CLI checks (bead 282–285). **PARTLY** for precision. The new test rule separates display values, but KA-01 and D.1 still print `1 t = 1.10231131 st` as an equality while §9.4 identifies the exact reciprocal (bead 166–170, 249–253, 263, 276). |
| BD-024 | **RESOLVED** for M0 scope. Registry validation covers every row and only the named smoke subset executes before closure (bead 272, 368). **RESOLVED** for the old KA-05 divisor conflict. Rev 4 controls and the physical inputs drive the calculation. See the new precision defect below. **PARTLY** for noise. The ledger protocol was reduced to titles, but the mandatory test taxonomy still lists lost ACK, killed worker and partial writes (bead 261–269, 372). |
| BD-152 | **PARTLY.** The added note requires all 18 unique asks, the upstream filing ID, the upstream cross-references and a registered runner check, consistent with ADR-VER-05 Records (plan 7082–7085). The pre-close checklist still allows a generic response/checkpoint and checks local consumer links (bead 94 versus 136–137). The unrelated FA treatment and integration material remains (bead 99–132). |
| BD-045b | **RESOLVED.** Frozen rule, source and vintage determine scoring. The new fixtures cover continuous and categorical outcomes, revisions, censoring and a rerun of the original forecast (bead 56–76, 172). |
| BD-073 | **RESOLVED.** The generated tests honor the gate tolerances and typed verdicts. Separate ROUTE-01 and ROUTE-02 suites each carry their own fixtures and pass line (bead 270, 275–277). |
| BD-083b | **RESOLVED.** The obsolete lattice wording is gone from the operative description. The note specifies five independent axes and tests the unbuilt zone, covered zone and REF-165 case (bead 20–24, 65–69, 235). |
| BD-103b | **RESOLVED** for the stage split. BD-103 uses `--arm m1-arm` and BD-103b uses `--arm m1-5-arm`, with separate scripts and checklist entries (plan 7263–7264). **PARTLY** for bridge coverage. Near-breakpoint tests and REF-616 are explicit. The copied ADR-GYM-02 still ends at the season table and omits the actual conditioning variables and the acceptable response-surface or cost-envelope forms (bead 72–85, 117, 175, plan 5731–5738). |
| BD-112b | **RESOLVED.** Both recovery ADRs and the on-time/late comparison are present, including preservation of missed duty and cost (bead 52–72, 145). |
| BD-125 | **PARTLY.** Same-bundle fields, source editions, clustered resampling, both holdouts and the confounding control are present (bead 73–83, 141). The test text still leaves the registered endpoint family, power and α allocation unspecified (plan 7091–7096), and retains the M1 KA-49 as a required M2 unit test (bead 235–236). |
| BD-171 | Still sufficient. The exact fixtures, accounting attribution and cap fallback remain intact (plan §58.1). |
| MILESTONE-M1 | **RESOLVED.** CLOSE-01 and WALL-01 now appear in the M1 exit checklist. ADR-VER-08 explicitly makes F3 a cap evaluated at M1 exit (plan 7108–7109). The perfect-information test is now in M1.5 with OR-WST-07. |
| WP-10 | **RESOLVED** for ownership. BD-099b is a WP-10 child and a hard prerequisite of M2. Its closure evidence has a new gap below. |

## New defects

- **Blocker — deadline propagation drops the arm.** The newly generated M0 checklist requires full GATE-TWIN-09 identity and rights under BD-003, although BD-003 owns rights and BD-040b supplies identity at M1 (plan 7867, 7901). It similarly lists unqualified GATE-DECIDE-01 under BD-084a, although the λ-certified arm belongs to M1 BD-084, which depends on BD-084a (plan 7894, 7939). Both pairs still use the same bare gate command and shared suite directory. `gen.py:1529–1554` promotes an entire register row when any closer is earlier. M0 requires only the rights and closed-form arms, and its records need to identify those arms independently.
- **Minor — KA-05 rev 4 adds a new false equality.** `500000 / 889230.77` is approximately `0.5622837365`. It rounds to `0.5622837` at seven decimal places, rather than rev 4’s `0.5622840`. The six-place display `0.562284` is correct (plan 9852–9855, BD-024 lines 78–81).
- **Major — BD-099b leaves positive replay evidence unnamed.** “Done when” requires two-world bitwise replay, but the only named result is REF-601, which can pass by rejecting everything. The generic e2e and determinism bullets supply no registered command or KA for the positive run. Bind the closure record to successful repeated execution of the same frozen artifact on each of two pinned worlds and to the host-import refusal (bead 7–12, 161–166, plan 7849–7851, 8001).

MILESTONE-M1.5 was also reread. It lists the independently selectable late Gym arm and reruns CLOSE-01 and WALL-01 at the checkpoint. Its hard prerequisite on BD-103b is present. No separate new defect was verified in the M1.5 checklist.
