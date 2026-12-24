# Landfill airspace

Airspace is the room left under a landfill's permitted surface. `fwaste airspace` reads one file that holds two surveys
of the same site and what was placed between them, and answers two questions: how much waste a cubic yard held, and how
much room is left where waste may go.

```bash
PIN="sha256:$(shasum -a 256 tests/e2e/bd-039/survey.json | cut -d' ' -f1)"
fwaste airspace auf --survey tests/e2e/bd-039/survey.json --pin "$PIN" --def gross
fwaste airspace status --survey tests/e2e/bd-039/survey.json --pin "$PIN" --def net_apparent --zones
```

That file is a worked example, not a real site, and both reports say `"scope": "synthetic"`.

## Follow placed loads back to the scale

[The three-load example](../tests/e2e/bd-039/loads.json) uses scale tickets, movements and parcel observations in
place of the two filed mass ranges. Try the same surveys a second apart, across a late approval for alternative
daily cover.

```bash
FILE=tests/e2e/bd-039/loads.json
PIN="sha256:$(shasum -a 256 "$FILE" | cut -d' ' -f1)"
fwaste airspace status --survey "$FILE" --pin "$PIN" --def net_apparent --as-of 2026-01-03T09:59:59Z
fwaste airspace status --survey "$FILE" --pin "$PIN" --def net_apparent --as-of 2026-01-03T10:00:00Z
fwaste airspace auf --survey "$FILE" --pin "$PIN" --def gross --as-of 2026-01-03T10:00:00Z
```

Four short tons of waste, two later reclassified as alternative cover and one of soil occupy ten cubic yards.
Before the approval, the 100 remaining cubic yards could hold 60 short tons at the observed rate. Afterwards
the net apparent calculation gives **40 to 60 short tons**. The gross factor is then **0.4 st/yd³**. None of
the seven tons disappears. The next commands keep the same file, pin and knowledge cutoff.

Read `result.custody.reconciliation.entries` for the links between measurements and placements. The first
load arrived the day before the opening survey. It used room the next day. The placement rollup under
`placed` includes every role, with separate day and year totals. All custody amounts are integer micrograms
written as strings. Account tokens, prices and vehicle IDs stay out of this trace.

For a local export, set `scope` to `operator` and keep the file private. Supply either the original mass
ranges or `mass.cell_entries`. The latter requires the following.

- Use surveys at the start of each named day. Include placements on the first date and exclude the last.
  Supply the receiving `cell_id` on every referenced zone. The current state of a zone governs room left
  today. The placement history describes what went there during the period.
- Set `unit` to `ug`. Supply `expected_loads` from the placement register and `known_from` for when that
  count and both surveys were available. Include one matching scale ticket, movement and recorded parcel per
  whole load. Every visible record must match. Exact retries count once. Splits, estimates and rehandles
  need other evidence.
- State each ticket's mass basis as `as_received`. The reader checks gross less tare, the movement mass
  and the observed parcel mass for each load. It uses the role effective on the last placement day as known
  at `--as-of`. Regular daily cover stays outside both the waste and alternative cover totals.

The pin identifies the supplied bytes. Reconciliation checks the records against each other and the declared
count. It cannot establish that the operator supplied every load or authorize a disposal decision.

## Review a survey before using it

Add `--plan` to either command to check the same inputs without returning a capacity or utilization factor.

```bash
FILE=tests/e2e/bd-039/loads.json
PIN="sha256:$(shasum -a 256 "$FILE" | cut -d' ' -f1)"
fwaste airspace status --survey "$FILE" --pin "$PIN" --as-of 2026-01-03T10:00:00Z --zones --plan
```

The example has three distinct movements, three tickets and three parcels. When `result.plan.ready` is
true, the next command reads the same file at the same time and checks the caller's grant again. A survey
with only filed ranges reports `mass_source: reported_ranges` and has no load review.

If the read refuses the evidence, its next command inspects the problem under the original pin. The
review keeps the refusal and its exit code. Inspect `result.plan.load_review.issues` for the first 20
problems in ID order within each group. `issue_count` includes the rest. One bad movement can hide
another problem on that same row. Recheck after each correction. At a cut before the register was
available the review withholds the counts and IDs. If the pin fails, restore the original file or
obtain an independently checked pin for the correction.

## Three factors that never stand in for each other

An airspace utilization factor (AUF) is mass over volume. The three differ in which volume.

| `--def` | Mass over | In the example |
|---|---|---|
| `gross` | waste and cover | 0.5623 st/yd³ |
| `net_apparent` | the surveyed change, after settlement | 0.6256 st/yd³ |
| `waste_only` | waste alone | 0.6500 st/yd³ |

Each report names its definition, its formula and the state its volume was measured in. It also gives the factor's
reciprocal, in cubic yards for each ton.

- Every input is a range, `["low", "high"]`, and every answer encloses all the values those ranges allow. Printed ends are
  rounded outward at six places.
- If the volume may be zero, the factor has no upper end: `"hi": null, "bounded": false`.
- Alternative daily cover is kept apart from waste. It never enters `gross` or `waste_only`, and `net_apparent` widens to
  hold both readings.
- `residual_yd3` is the surveyed change less waste plus cover minus settlement. A gap keeps its sign and is not spread over
  the inputs.

## Room left

`status` adds up the zones three ways: everything permitted, what can take waste, and what is open today. A zone can take
waste only if it is authorized, accepted, not under final cover, and has room. `--zones` lists each zone with everything
that stops it. Space applied for and not yet permitted is shown apart and never counted.

With `--def net_apparent`, `status` also gives the tons the usable room takes if the next loads behave as the last ones
did. The other two definitions leave out cover or settlement that the remaining room will also have, so they answer
`"status": "unsupported"` and name what is missing.

## What is refused

| Code | When |
|---|---|
| FWASTE-REF-114 | The two surveys are on different datums, or one still holds stockpiles, roads or berms |
| FWASTE-REF-115 | Settlement is counted as room in a zone that cannot take waste |
| FWASTE-REF-165 | Settlement under final cover is counted as room, with no authorized refill |
| FWASTE-REF-109 | A movement or ticket depends on an estimate instead of a qualifying scale and tare |
| FWASTE-REF-146 | The scale, movement and observed load disagree, even by one microgram |
| FWASTE-REF-254 | The inventory is incomplete, mismatched, outside the period or unavailable at this cutoff |
| FWASTE-REF-530 | The file is not the one the pin names |
| FWASTE-REF-532 | A visible ID is reused with conflicting records |
