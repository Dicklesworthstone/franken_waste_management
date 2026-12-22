# Haul paths

What it costs to reach a landfill depends on the roads, the truck and the law. `fwaste geo` and `fwaste market` read one
file that holds a dated travel snapshot and the paths worked on it, and show each path's minutes, its delivered cost and
what stops it.

```bash
FILE=tests/e2e/bd-039/network.json
PIN="sha256:$(shasum -a 256 "$FILE" | cut -d' ' -f1)"
fwaste geo snapshot list --network "$FILE" --pin "$PIN"
fwaste geo snapshot show roads-2026-06 --network "$FILE" --pin "$PIN"
fwaste geo time --network "$FILE" --pin "$PIN" --from cell-17 --to north-landfill
fwaste market paths --network "$FILE" --pin "$PIN" --origin cell-17
fwaste market catchment show north-landfill --network "$FILE" --pin "$PIN" --paths
```

That file is a worked example with one origin and two landfills, and every report on it says `"scope": "synthetic"`.

## What each answer rests on

- **A leg runs one way.** A path needs every leg of its loaded way and its way home. Take one away and the path that used it
  reports `no_road`; the others do not change.
- **Time** is the loaded drive, out only. Loading, unloading and waiting are named as left out. Each path lists its legs,
  with the vehicle and the hours the minutes were measured for.
- **Delivered cost** is dollars for each short ton: driving out and back over what the truck carries, plus every charge on the
  way. It is a range from the cheapest case to the dearest, rounded outward to the cent.
- **Law is never a price.** A path that flow control, a franchise or an import ban forbids is listed with that reason and no
  cost.

## Catchments

`market catchment show` compares a landfill's cheapest usable path with every other landfill's, for each origin.

| Standing | Meaning |
|---|---|
| `dominated` | It costs less over the whole of both ranges |
| `contested` | The ranges overlap, so either could cost less |
| `lost` | Another landfill costs less over the whole of both ranges |
| `unreachable` | No usable path reaches it |

A catchment names its path set and its price basis, and always says `"legal_market": false`. None of these commands searches
for a route or picks one.

## Older paths on newer roads

The path set carries the digest of the snapshot it was worked on. If the file's snapshot has changed at all, `geo time`,
`market paths` and `market catchment show` stop with FWASTE-REF-231, even when its id and every distance are the same. The
reply names both digests and the command that shows the snapshot to work from.

## Check it

`FWASTE=path/to/fwaste bash tests/e2e/bd-039/run.sh` works every answer again in exact fractions, for these commands and for
[`fwaste airspace`](airspace.md), on the worked files and on random ones.
