# Which records would you check first?

A Texas filing and a calculation from federal records put two landfills in
opposite orders. How many of these disagreements would an investigator
encounter by checking three files? What would change if one reported unit
were wrong?

The answer depends on the question. Whispering Pines is a good place to
look for discrepancies. Its 2023 federal report shows **22.2986 metric tons**
received, alongside a positive calculated balance of more than seven
million metric tons. A large balance says little about how much a site could
receive in a month. The [intake interruption study](intake-interruptions.md)
uses the reported pace separately and tests the effect of competition
for the same receivers.

Use the [verified atlas bookmark](us-waste-twin.md#read-a-current-edition).
Keep the reports, links and command output local. The study uses restricted
California SWIS material. All dates below refer to the retained versions.
A later capture of an earlier filing cannot establish what an operator knew
at the time.

## Read the pair matrix

Choose **Capacity review** from the landing page. The triangle has one cell
for each unordered pair of the 52 optional reporters, sorted by state
remainder on each axis. The diagonal marks the same ID on both axes.
Select a cell or use the two record selectors. Arrow keys move through
the triangle. Enter opens the first record. The selector between the two
arrows steps through all 172 original reversals, including ones whose
ranges now overlap.

1. Leave the three selected records in place. Choose **My list**, then
   change the range to 20%. The fixed list still reaches 40 strict pairs.
   Choose **Most pairs** to optimize again at that width.
2. Select **Three Texas reviews** to reset. Change the selection rule to
   **Largest gaps**. This compares relative gaps. A high gap need not
   produce many reversals. Read **New by slot** for the contribution
   of each additional file after allowing for shared pairs.
3. Open **A 70 lb/yd³ entry** and compare the trial conversion with the
   filed row. Expand each group to inspect lost, gained and surviving
   pairs. Only the trial table changes. Use **Two negative balances** to
   see the two separate August checks.
4. Choose **Two dates at Forward**. The federal timeline and the state
   activity rows explain why a single-date comparison is missing. Open
   **Badlands in California** and **Test intake** to follow the same
   program ID into the other study. The federal and state quantities
   remain separate throughout.

The local URL records the edition, range, rule, list, inspected pair,
reporter and hypothetical rate. It omits free-text searches. A different
edition refuses that address with `FWASTE-REF-530`. Return to the verified
landing page before selecting a new comparison.

## Follow two records

Start with Whispering Pines (`1002514`, permit 1193) and Grand Prairie
(`1000090`, permit 996C). The Texas AS-187 extract puts Grand Prairie ahead
by **3,068,716 short tons** of reported remainder. The frozen calculation
from EPA data puts Whispering Pines ahead by **2,140,582 to 2,140,583
short tons**, rounding the limits outwards. Both orders survive an independent
10% expansion of each balance. The closest leads are then 2,686,050 and
744,807 to 744,808 short tons. At 20%, the federal ranges overlap.
A disappearing disagreement means we lost a strict ordering. We gained
no evidence that the filings agree.

The [reader](../tools/decision_checks/capacity_review.py) compares a lower
balance `x` and a higher balance `y` on each side. With a width of `w`
percent the higher balance stays strictly higher only while
`(100 − w)y > (100 + w)x`. The pair stops counting at the smaller of the
two values of `100(y − x)/(y + x)`. For these two records the federal side
limits the comparison at exactly `62642058900/4084600589` percent, about
15.34%. Touching endpoints count as unresolved. The four widths are
sensitivity tests with no assigned probabilities.

### What one field can change

AS-187 row 157 reports 10,827,777 cubic yards and 70 lb per cubic yard at
Whispering Pines. At that rate, multiplying the reported volume and dividing
by 2,000 gives 378,972.195 short tons. The filed remainder is 378,972.
The calculation below holds the cubic yards and every other record fixed.
It replaces only this one conversion, leaving the source data intact.

| Assumed lb/yd³ | Resulting short tons, rounded outwards | Original 22 pairs lost | New pairs | Pairs left |
| ---: | ---: | ---: | ---: | ---: |
| 400 | 2,165,555–2,165,556 | 5 | 0 | 17 |
| 800 | 4,331,110–4,331,111 | 11 | 0 | 11 |
| 1,200 | 6,496,666–6,496,667 | 16 | 0 | 6 |
| 1,600 | 8,662,221–8,662,222 | 19 | 1 | 4 |
| 2,000 | 10,827,777 | 20 | 3 | 5 |

The rate that would exactly reproduce the frozen federal balance is about
1,486.76 lb/yd³. Equality cannot tell us the correct rate. Check the original
field, its units, the permit boundary and the reporting date before using
either figure. The alternative never produces a replacement ranking. A
conversion can change unrelated comparisons involving the same site, and
the number of disagreements can rise again.

## Trace the denominator

The [source reconstruction](../tools/decision_checks/texas_source.py) starts
with the 2023 municipal filings in the December 2026 EPA archive. It links
them to retained FRS and Texas records and then compares every included
identity and quantity to the [P02 cut](../.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/).
An A link uses a matching program identifier. A B link uses a shared
name token within one kilometre. R marks the wider match used for
sensitivity only. A link is a candidate association between program records.

* **98 Texas reporters** yield 76 matches and 22 unmatched records. Keep
  another 22 matched records outside the comparison because they were
  closed, shared a permit or had only a relaxed match. Several reasons can
  apply at once. Count shared permits before filtering.
* **54 open A/B matches** have an unshared, positive state remainder.
  Sum the counted permits, preferring type 1 where available. Keep every
  associated permit visible. The Edinburg match has 2302 and 956C. Only
  956C contributes to the state quantity.
* **Two mandatory reviews** have a negative calculated remainder. Edinburg
  (`1007276`) and Austin Community (`1007894`) stay outside the optional
  budget. The calculation uses the union of historical and annual disposal,
  once per placement year. Conflicting totals block the calculation. Add
  eight months at the reported 2023 pace for the August 31, 2024 comparison.
  Those eight months are extrapolated. Subtract that cumulative mass from
  design capacity, then divide by 0.90718474 metric tons per short ton.
  Preserve the sign.
* **52 optional records** produce 1,326 pairs. Within the benchmark use the
  cumulative mass rounded to whole metric tons in the frozen join. The reader
  also computes all four edge sets before that rounding and checks the
  mandatory set and direction of each nominal disagreement. Any difference
  blocks publication of the comparison.

The separate federal check starts with **191 reporters** across Texas and
California. Of 151 open reporters, 149 have the required 2023 disposal
history. It finds nine negative federal balances at December 31, 2023.
The tenth source finding concerns the Texas compaction field. The
[original task reader](../tools/decision_checks/contradictions.py) checks
each task identity, kind, site, order and position within the first 20
against the complete queue when supplied. The August mandatory set and
the December findings have different dates and eligibility rules.

## Spend one, two or three equal review slots

For an investigator interested in distinct disagreements, a pair counts
once even if both endpoints are selected. Compare the largest absolute
relative gaps, the highest numbers of incident pairs, a greedy selection
of newly reached pairs, and all subsets. Break ties by ascending facility
ID. The original three selections reach 22, then 20, then 18 additional
pairs. Adding their individual totals would count one pair twice.

| Width | Certain opposite orders | Original three | Three largest relative gaps | Untouched by original three | Best single IDs |
| ---: | ---: | ---: | ---: | ---: | --- |
| 0% | 172 | 60 | 26 | 112 | 1002514 |
| 5% | 116 | 58 | 25 | 58 | 1002514 and 1006465 |
| 10% | 87 | 56 | 24 | 31 | 1002514 and 1006465 |
| 20% | 48 | 40 | 14 | 8 | 1006465 |

All 22,100 nominal triples were checked. The unique best triple is
Whispering Pines, Turkey Creek and McCommas Bluff. It still achieves
the best count at each wider setting. With only one review at 20%,
Turkey Creek reaches 15 and Whispering Pines reaches 12.

The minimum number needed to reach every nominal disagreement is 31.
The supplied 31 IDs cover every pair. A partition of the 52 records into
21 groups also shows why fewer cannot work. Every two records in the same
group disagree, so at most one per group can remain unreviewed. Both
witnesses are checked against the entire graph. The certificate applies
only to the unmodified nominal comparison.

The original limits still apply to each search. At most 64 eligible records,
three choices, 25,000 subsets per budget, 100 ms and 4 MiB of working
storage. A timeout withholds a new study. The published comparison always
assumes equal costs. Use the [native task workflow](../README.md#review-texas-discrepancies-beside-the-ranked-queue)
for unequal-cost refusal and the ranked economic decisions. This count
cannot price a review, resolve a discrepancy or authorize action.

## Compare California on its own terms

The California reader retains 93 federal reporters, including 22 without
a match. Of 71 linked records, 14 fall outside the open A/B unshared
comparison. The 57 remaining records include Forward Landfill (`1004010`).
Its two activities report different dates in 2002 and 2020. The historical
benchmark preserves their combined amount and the latest date. Withhold
a single-date screen. The other 56 cases put the conditional federal
amount inside the state band in 27 cases, above in 20 and below in nine.
Inspect the explicit registry conflicts, including 29 grade B links.
An apparent match does not settle identity.

At Badlands (`1000046`), SWIS activity row 1045 reports 4,900,000 cubic
yards remaining on June 1, 2022. Applying 0.40 to 0.90 short tons per
cubic yard gives **1,960,000–4,410,000 short tons**. At that date the
federal reconstruction gives **48,702,861–48,702,862 short tons**.
This uses the submitted cohorts through the measurement date, the
[retained partial-year convention](../tools/decision_checks/california.py)
and an explicit extension when observations end earlier. Neither figure
establishes available stock today. Follow the same ID into the national
interruption example to see why reported annual intake and alternative
destinations also matter.

## Reproduce the comparison

Run from the repository root. The explicit replay reads the retained
EPA and SWIS archives and the original atlas inventory. It checks the
whole airspace history and both state comparisons. Keep output private.

```bash
tool=tools/decision_checks/capacity.py
python3 -I -B "$tool" --replay check
python3 -I -B "$tool" --replay site 1000046
python3 -I -B "$tool" --replay rate 1002514 --rate 1200
python3 -I -B "$tool" --replay review 1002514 1006465 1006817
```

To check a saved ranking, add `--queue "$work/native/queue.json" --report
"$work/native/ranked.json"` to the last command, using the private folder
from the [native example](../README.md#review-texas-discrepancies-beside-the-ranked-queue).
Each task linked to one or more review sites appears once. The hashes
refer to the unchanged bytes. The check cannot authenticate the supplied
economics. The atlas pages contain no private queue.

## Ask a saved edition

If the current program reports a page or software mismatch, get the
[approved reader and release](us-waste-twin.md#reopen-with-the-approved-reader)
from the separate installation record. Use the recorded Python environment
in a trusted checkout containing the approved Git commit. Keep the answers
private.

```bash
tool=tools/decision_checks/capacity.py
saved=(--reader "${APPROVED_READER:?Full trusted Git commit required}"
       --expect "${APPROVED_RELEASE:?Recorded manifest SHA-256 required}"
       --receipt "${SAVED_RECEIPT:?Saved CURRENT installation receipt required}")
python3 -I -B "$tool" "${saved[@]}" check
python3 -I -B "$tool" "${saved[@]}" review 1006538 1002514 1003044
python3 -I -B "$tool" "${saved[@]}" review 1002514 1006465 1006817
python3 -I -B "$tool" "${saved[@]}" shifts 1000046 1003918 --day 4
```

The two lists reach 26 and 60 disputed pairs at the original balances.
Look at `.result.tests` for the counts as uncertainty increases. To
include saved tasks, pass both queue files as above. The reader checks
the exact task bytes against the saved study and rejects changes during
the review. It leaves the ranks and the active edition alone.

Omit `--receipt` to require the confirmed default and the current link to
match the two pins throughout the read. In this mode `installed` is true.
With an explicit receipt the answer applies only to the named snapshot
and `installed` is false. A candidate receipt is insufficient. Either way,
`edition` is `SNAPSHOT`. Check `reader`, `release`, `selection` and
`study_pins` before comparing results across editions.

All capacity commands accept these pins. The approved reader verifies the
edition and answers from its saved studies in one isolated process.
`replayed` is false. Rebuilding from the original captures requires the
separate `--replay` procedure above. A successful read grants no export,
operating or pricing authority.
