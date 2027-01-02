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

## Which roads and prices were available

An installed CLI carries the same example. Run these commands in any directory. The first read shows the
roads. The second stops with `FWASTE-REF-253` and exit 5. There is no price or recorded itinerary at that
cut. The suggested command lists the roads visible to the caller if the grant allows it.

```bash
FILE=fwaste:example/network
PIN="$(fwaste robot-docs tour | jq -er '.result.examples.network.sha256')"
fwaste geo snapshot list --network "$FILE" --pin "$PIN" --as-of 2026-06-30T00:00:00Z
fwaste market paths --origin cell-17 --network "$FILE" --pin "$PIN" --as-of 2026-06-30T23:59:59Z
```

One second later both inputs are available. Preview the same read and inspect the result.

```bash
fwaste market paths --origin cell-17 --network "$FILE" --pin "$PIN" --as-of 2026-07-01T00:00:00Z --plan
fwaste market paths --origin cell-17 --network "$FILE" --pin "$PIN" --as-of 2026-07-01T00:00:00Z
```

The direct northern path costs $52.80–$61.07 per short ton. The southern transfer costs $45.88–$57.39.
The ranges overlap. Flow control stops the northern transfer. Changing a price cannot make it admissible.

Now set `st_per_day` to `"0.000"` on the direct path in a separate copy of the example. Pin the changed
file. The drive still takes 30–39 minutes, but the northern landfill has no priced path. If the recorded
rule also changes to allow the transfer, the northern offer becomes $60.24–$69.14. Even its low end exceeds
the high end of the southern offer. The northern standing changes from `contested` to `unreachable` and
then to `lost`.

The v1 file gives dates, with no time of day for publication. A snapshot enters the list on its `as_of`
date in UTC. Path reports require that snapshot and the path set's `priced_on` date. Even `geo time`
uses the set to choose its recorded legs. These date checks cannot establish the actual hour of receipt.
A preview checks the same selection, file pin and route inputs. Following it checks the grant and file
again. A missing file or mismatched pin gives `FWASTE-REF-530` in either mode.

## What each answer rests on

- **A leg runs one way.** A path needs every leg of its loaded way and its way home. Take one away and the path that used it
  reports `no_road`; the others do not change.
- **Time** is the loaded drive, out only. Loading, unloading and waiting are named as left out. Each path lists its legs,
  with the vehicle and the hours the minutes were measured for.
- **Delivered cost** is dollars for each short ton: driving out and back over what the truck carries, plus every charge on the
  way. It is a range from the cheapest case to the dearest, rounded outward to the cent.
- **Law is never a price.** A path that flow control, a franchise or an import ban forbids is listed with that reason and no
  cost.
- **Capacity** is the recorded daily limit in short tons. A zero limit adds `zero_capacity` to `stopped_by`
  alongside any road or legal constraints. A missing limit means none was recorded. A positive figure
  says nothing about how much is already committed.

A negative distance or daily limit, a reversed time range or a transfer at an unlisted facility makes
the input unusable (`FWASTE-REF-254`). Correct the export and recompute the pin. A missing return road
alone stops the price for that path. The one-way loaded drive can still be measured.

## Catchments

`market catchment show` compares a landfill's cheapest usable path with every other landfill's, for each origin.
An origin with no recorded itinerary is still listed as `unreachable`. Only paths with a price can supply
the comparison or the service named in `basis.service`. If the priced paths from one origin describe
different services, `market paths` still shows each offer. The catchment and its preview return
`FWASTE-REF-210` until the comparison uses one service for that origin.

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

`FWASTE=path/to/fwaste bash tests/e2e/bd-039/run.sh` checks the date boundaries, follows the exact recovery
and repeats the calculations in exact fractions for these commands and for [`fwaste airspace`](airspace.md).
The default uses the worked files and 20 random pairs with seed 39. When the runner supplies a private
`FWASTE_E2E_CAPTURE` directory, it keeps the original output of each step there.

To see exactly what the registered check will run, then run it with the installed worker binary, use

```bash
bash tests/e2e/bd-039/run.sh --registration | jq '.steps | length'
bash tests/e2e/bd-039/run.sh --registered
```

The registered run fixes the seed and the examples. Of 263 commands, 254 succeed and three each return
exit 3, 4 and 5. These include a comparison across services, an obsolete road digest and a request made
before publication. [The reference calculation](../tests/e2e/bd-039/answers.py) uses the input files
and exact fractions. The host compares its results with [the pins](../tests/e2e/bd-039/answers.sha256)
before accepting worker output. The offline verifier uses those same pins to catch a changed answer
even when its log digest has been recomputed. Change them only with a reviewed change to the cases or
the reference calculation. Never derive them from CLI output.
