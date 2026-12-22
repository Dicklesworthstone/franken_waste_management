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
| FWASTE-REF-530 | The file is not the one the pin names |
