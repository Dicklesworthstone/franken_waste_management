# State records beside the federal filing

EPA's greenhouse gas program gives a landfill's design capacity and what it has taken in. Texas and California
publish what the operator says is left. For 110 landfills both can be put on one date and in one unit. This
page shows how to read them together, see who is on record for a site, and list the sites where the two sources
cannot both be right.

State records are for internal use here. The file below holds site figures and names, so keep it under `data/`,
which git and the build fleet both ignore.

## Prepare the file

The program verifies the retained December 1 captures, joins them to the federal reporters and dates every
figure. Add each later SWIS capture with its manifest digest, oldest first.

```bash
python3 -I -B tools/decision_checks/state_cards.py --out data/cards/state.json
```

It prints the file's pin and three counts: sites, sites with a comparable figure now, and sites whose filing
changed between captures. A later capture adds a dated card and leaves the earlier one as it was, so a question
asked at an earlier date keeps its answer.

If you restored the BD-001 mirror, it can supply the federal filings for this step. You still
need the Texas tables and the private California capture. Reuse the complete federal page
directory from the [index rebuild](../README.md#rebuild-the-federal-index-from-a-restored-mirror)
or choose a new private directory. Keep the card file outside both the store and those pages.

```bash
python3 -I -B tools/decision_checks/state_cards.py \
  --from-mirror data/bd001-public/store --pages data/federal-pages \
  --as-known-at 2026-12-01T05:46:55Z --out data/cards/state-dec1.json
```

The mirror admitted the federal release at 05:46:24 UTC. The last state source used by
the first edition arrived at 05:46:55 UTC. For a later edition, add `--swis DIR SHA256`
and advance the cut to at least that observation's receipt time. A cut before an input
became available refuses the build and leaves the output path unused. The receipt records
the federal inventory separately, so the same filings and state inputs yield identical
card bytes from either source. Both routes keep export disabled.

## Find what changed at each release

Use `--changes` with one or more later SWIS observations. For each, supply the
directory and capture digest from its receipt. Pass the directories oldest first.
Choose an unused file in a private directory. This example uses two observations.

```bash
CARDS=data/cards/state-later.json
receipt=$(python3 -I -B tools/decision_checks/state_cards.py --out "$CARDS" --changes \
  --swis "$SWIS" "$SWIS_PIN" --swis "$NEXT_SWIS" "$NEXT_SWIS_PIN") &&
CARDS_PIN=$(printf '%s' "$receipt" | jq -er .pin) &&
printf '%s' "$receipt" | jq '.changes.steps[] |
  {known_from, newly_flagged, now_overlapping, no_longer_comparable, changed_ids}'
```

`revised` counts different filings between the first and last editions. It
ignores the order and row numbers of the same records and keeps duplicate
records distinct. The card still cites the exact source rows from each release.

Each step compares consecutive California observations. `changed_ids` names
the federal reporters and the fields that changed. A change in a recorded
role need not affect a capacity comparison. Check `changes.changed_again` for
reporters with multiple changes, including ones that returned to the original
filing. The times show when the evidence became available.

The comparison uses the filed design capacity, the density range of 0.40 to
0.90 short tons per cubic yard and bounds rounded outward to whole short tons.
`newly_flagged` lists new disagreements. `now_overlapping` counts only prior
disagreements whose ranges now intersect. When evidence drops out, check
`no_longer_comparable`. Use the reporter ID with `site show --members` and
`--as-of` set to the step's `known_from`, then repeat at `previous_known_from`
to see what changed. Keep this receipt and the underlying records private.

## Ask about a site

Set `INDEX`, `PIN`, `CARDS` and `CARDS_PIN` to the two files and their pins. The federal index comes from
`tools/decision_checks/site_index.py`.

```bash
fwaste site search --id 1000046 --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste site show 1000046 --set --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste set show remaining:hh:1000046 --members --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste owner show 1000046 --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
```

Search matches federal records. Include both state flags to check the card file
and carry it into the suggested `site show --set` commands. The hits stay the
same, including sites without a state match. Follow the command for a listing
to open that exact listing at the search cutoff. Each read checks the file pins
and the caller's mandate again.

`site show --set` gives the current comparison at the requested date. When the sources can be compared,
follow its `set show --members` action to see each amount with its release, row, unit, date and notice,
plus any earlier readings. `site show --members` includes the same detail directly. If the ranges disagree,
the detailed set's `task.next` opens the conflict and explains which evidence would help resolve it.
The commands keep the two pins, the caller, the date and any selected capacity band.
Opening a refused point as a set also keeps the age limit. If the measurement is too old,
`FWASTE-REF-231` offers an explicit read of the dated filings without the limit. The report
and its investigation task stay the same when you reopen it.
If the state has no comparable figure at the cut, either point request returns
`FWASTE-REF-230`. Follow the suggested site lookup for the reason and the available records.

For a comparable site, `state_evidence.inputs` holds only the amounts used.
Check `excluded_records` for other rows at the same site. Each keeps the
source key, row number and reason for exclusion. Look up that key in
`state_evidence.sources` for the release and notice. When the whole site
is excluded, `records` contains all its rows and `excluded_for` says why
there is no comparison.

For a Texas site marked `shared_permit`, open the detailed set. The
`permit_cases` field appears when two or more reporters could receive
the same amount after applying the permit type filter. The site stays
out of the benchmark. To inspect a case, start with each reporter's
`fixed_st`, then credit each disputed permit once to the reporter under
`assigned_to`. A null recipient leaves the permit unassigned. The
reporter keys are HH numbers.

`attributed_bounds_st` gives each reporter's range across those choices.
Adding the upper ends can count the same permit twice. Use the joint
totals in a single assignment instead. For large groups, `assignments`
is null. The full choices still appear in `permits`. Keep each single
match fixed and choose one of the listed candidates or none for every
other permit. Each row cites the same release and measurement date.

### Test a capacity requirement

To ask whether the filings support at least five million short tons of
remaining capacity on the measurement date, supply a whole number of short tons.

```bash
fwaste set show remaining:hh:1000046 --members --threshold-st 5000000 \
  --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN" \
  --as-of 2026-12-01T05:46:55Z
```

Read `state_evidence.comparison.threshold` and the earlier comparisons.
Each source says `at_least` if its whole range clears the requirement,
`below` if none of it does, or `depends` if the answer varies within
the range. Equality counts. The test uses the bounds before rounding to
whole tons. A wholly negative federal remainder goes to review without a
capacity answer. On a disputed permit, inspect `at_least` in each assignment
to see which reporters would clear the requirement together.

The same option works on `site show` and `twin conflict show` with both
files pinned. The requirement follows the suggested set and conflict
lookups. It leaves the evidence, contradiction and age checks intact.
These comparisons describe historical filings. They cannot authorize a load.

### Replay both state decisions

Run the installed reader against the original federal index and the state
file built above. Pass the December correction first, then each later
capture used in that file. Keep the step log and summary private.

```bash
tests/e2e/bd-204/run.sh --installed --binary fwaste \
  --index "$INDEX" --cards "$CARDS" \
  --swis "$SWIS" "$SWIS_PIN" --swis "$NEXT_SWIS" "$NEXT_SWIS_PIN" \
  --exports data/decision-replay
```

The replay follows the commands returned by the reader for a Texas and a
California reporter. It checks the decision on both sides of each admission
against calculations from the original releases. It also inspects omitted
rows at other comparable sites and enumerates the shared Texas permits
from each reporter's side. Running the script without arguments keeps the
original frozen source study.

Choose a new directory under `data/` for `--exports`. The replay creates
two local simulation mandates there, tries a denied write, protects an
existing note, follows the approved preview and retries the same stale
command. It compares the entire file with the allowed federal fields and
the state notices visible at that cut. The files remain private. Omit
`--exports` for a read-only investigation.

The separate `owner show` action uses the exact listing and its source files. It leaves out the
capacity assumptions. `owner show` takes a site or a name. A name must match a printed name in full, apart from
case, periods, commas, spacing and a final `Co` or `Company`. Longer names that contain it are listed
separately and never merged.

You can paste a reporting parent with its printed share. `Example Co (66.7%)`
finds `Example Company`. A blank `(%)` leaves the share unknown. A malformed
suffix such as `(6.6.7%)` stays part of the search text. The name search
keeps different characters distinct, including a circled digit and an
ordinary digit. Check each statement's role, filing date and source row
before treating a name match as evidence.

For a site, read `result.owner.statements`. Each parent keeps its reporting
year and share. Each owner and operator has a separate statement, even if
both give the same name. A California role cites its table, row, response
digest, capture time and site match grade. The grade applies to the site
link alone. `known_from` is when the whole card became available. A recorded
start counts from the beginning of that UTC date. Until then the statement
says `starts_later`. A missing date stays `start_unknown`.

Follow a role's `parent_comparison.name` or `.brand` in
`owner.parent_statements.names` or `.brands`. The values are zero-based
positions in `owner.statements`, so joint parents retain their own shares
and citations. An exact normalized name is the strongest signal. A shared
prefix is a weaker clue limited to Republic Services, Recology, Waste
Management and Waste Connections. The comparison says `unresolved` when
neither applies, or `no_reported_parent` when there was no name to check.
These clues establish neither a legal relationship nor present control.

`owner.earlier` gives each previous state filing as it stood on admission.
Read `changed_roles` to see which filings changed at `next_known_from`.
Changing a start date counts. Renumbering the same rows leaves the list
empty. A missing row in a new filing supplies no end date for an old role.
Use the earlier `known_from` as `--as-of` to repeat a name search then.

Both sides are ranges in short tons on the date of the state's measurement:

| Side | Range |
|---|---|
| Federal | Filed design capacity, less disposal to that date. After the last federal report, disposal continues at that year's rate. |
| Texas | Tons the state published for the counted municipal permits. |
| California | Filed cubic yards at 0.40 to 0.90 short tons per cubic yard. |

Add `--capacity-band-bps 1000` to allow the design capacity to be off by 10%. Add `--max-age-days` to refuse a
state figure older than you can use. Asking for one number with `--point` is always refused. The refusal keeps the
set and gives a command that shows it.

## Find the disagreements

Use `--as-of` with a UTC timestamp to reopen a comparison. The source notices on
`twin contradictions`, `twin tasks`, `twin bench plan` and `twin bench` come from
the cards in force at that second. They include the filings behind exclusions
and recorded roles. A download becomes visible when the complete card is
available. Use `--state CA` or `--state TX` to narrow both the sites and the
notices. The state file digest always identifies the complete input file.

```bash
fwaste twin contradictions --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN" --state CA
fwaste twin tasks --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste twin conflict show remaining:hh:1000046 --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
```

Sites that took in more than their filed design capacity come first, then the widest gaps. Read the count with the
ladder beside it, `apart_if_design_is_off_by_bps`. Two exact filings almost never agree to the ton, so the count at
zero is large. On the December 20 capture it falls from 88 of 110 sites at zero to 50 at 10% and 8 at 50%.

Each task names the record that would settle its disagreement. Tasks carry no price, because no cost has been
measured for any of them.

## See how the two sources agree overall

```bash
fwaste twin bench plan --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste twin bench --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN" --capacity-band-bps 1000
```

`bench plan` counts who is in the comparison and why each of the others is left out, before any result. `bench` adds
the quartiles. For Texas it divides the room EPA's figures leave by the tons the state reports. For California it
gives the density that would make the two sources agree, and counts the sites where that density falls outside 0.40
to 0.90 short tons per cubic yard. A design band turns each quartile into a wider range.

A state with no comparable filings reports `null` for the measure and unit.
If reporters in the same state mix short tons and cubic yards, the plan
and the calculation both return `FWASTE-REF-100`. A ratio and a density
cannot share a median. Check the state records and their units together
at the selected cut. Use `--state` to read a different state separately.

Across 54 Texas sites the median ratio is 1.01, with quartiles at 0.71 and 1.29. The sources agree in the middle, but
at half the sites they differ by more than a quarter. Only two states are covered, so the result carries
`"national": false`.

## Check the links

```bash
fwaste twin link stats --index "$INDEX" --pin "$PIN"
fwaste twin link review lmop:21203/hh:1007615 --relation --index "$INDEX" --pin "$PIN"
```

`link stats` counts every LMOP listing and federal reporter and lists the links that need a person: two listings on
one reporter, or two points more than 10 km apart. In the December 1 release 1,121 listings carry the ID of a
reporter in it. Two of them share one reporter, and 42 sit more than 10 km from theirs. Another 211 listings carry an
ID the release does not hold.

Read `result.link_stats.annual_disposal` for the RY2023 disposal reported in
metric tons as disposed. Each reporter contributes at most once. `linked.lo`
counts reporters with one link and no review flag. `linked.hi` also counts
each pending reporter once if a reviewer can confirm a match. The difference
is `awaiting_review`. Follow the edge IDs in `pending` to see the competing
listings. Confirmation would establish a site match only.

The bounds cover reported amounts only. `missing_annual` lists reporters
whose amount is unknown. If no amount is known, the totals and bounds are
null. A filing of zero still counts. With `--state`, the amount belongs to
the reporter's state even if a listing gives a different state. The review
queue shows a cross-state edge from either side.

In the December 1 index, 926 reporters supplied an annual figure and 199
did not. The 45 flagged links involve 44 reporters. The two listings that
share a reporter point to a single filing of 3,283,985.3 metric tons. Adding
one copy per listing would count that amount twice.

`link review` puts the two records side by side. With `--relation` it says what a shared ID can support. It can join
two records of one site. It cannot join permitted units, and it says nothing about ownership. A pair more than 10 km
apart is refused with both records shown.

### Compare two assignments for a tied reporter

To see how a tie affects the amount, save one local Sim scenario. The
example uses one of two listings for the same reporter. Supply a current
Sim mandate for the named reviewer that permits `twin.link.review` and
`twin.link.stats`. Keep the file private.

```bash
fwaste twin link review lmop:21203/hh:1007615 --index "$INDEX" --pin "$PIN" --world sim --principal "$REVIEWER" --mandate "$GRANT" --as-of 2026-12-01T05:46:55Z --disposition assign --out assigned.json --plan
```

Inspect `result.plan.review.scenario` and the alternative edges. Run the
returned `next_actions[0].argv` to save exactly those bytes. The command
checks the grant again, including its current expiry. A retry accepts an
identical file and leaves any other file intact. To compare against
leaving the reporter unassigned, repeat the preview with
`--disposition withhold --out withheld.json`. Use the digest for that
choice. Both choices require a tied edge with coordinates in the same
state no more than 10 km apart.

The save returns a statistics command if the grant permits it. A separate
reader can also supply the file and its `result.review.digest` in Replay.

```bash
fwaste twin link stats --index "$INDEX" --pin "$PIN" --world replay --as-of 2026-12-01T05:46:55Z --review assigned.json --review-pin "$REVIEW_PIN"
```

Compare `annual_disposal.if_applied.linked` with `annual_disposal.linked`
under `result.link_stats`. Assigning this reporter raises the lower end by
3,283,985.3 metric tons. Withholding it lowers the upper end by the same
amount. The reporter's `annual_2023` retains the decimal places of the
filing. The bounds use the common scale needed to add all the filings.
Each file describes one reporter. The original review queue and
source records stay intact. The cut dates the inputs. The digest checks
the supplied scenario, without attesting who made it or resolving the
identity question.

## Export a card

Preview the redacted file before writing it. The preview reads both pinned inputs and checks the site,
the parent directory and any previous card. It leaves the destination alone.

```bash
fwaste twin card export hh:1000046 --out card.json --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN" --plan
```

Read `result.plan.export` for the proposed digest, byte count and withheld fields. Run the returned
`next_actions[0].argv` to write at the same cutoff. The command checks the caller's grant and inputs
again. Compare `result.export` with the preview. Previewing does not reserve a file or authorize sharing.

The preview returns `result.plan.out_pin` and includes it in the follow-up
as `--out-pin`. It is `absent` for a new path or the SHA-256 digest of the
previous card. If an earlier card appears, disappears or changes after the
preview, the command returns `FWASTE-REF-530` and leaves the file alone.
Inspect the path and rerun the original preview without the stale pin.
You can also pass `--out-pin absent` directly when choosing a fresh path.
Creating a new file requires a directory that supports hard links. The
writer links the complete file into place only if the path is still free.
Keep one writer per path when replacing an existing card.

Choose a neutral destination name in a private directory. The preview,
write receipt and executable command contain the path. A failed export
omits the destination filename and any notes in the existing file.
On Unix the writer creates cards, link reviews and their partial files
with owner-only permissions. A card over 1 MiB cannot be read back for
replacement, so preview and write both refuse it with `FWASTE-REF-530`.

For an input filename that looks like an option, attach it with `=`, as
in `--index=--plan` or `--cards=-h`. Follow-up commands keep those values
attached so they cannot turn into options.

The file holds the site's EPA filing and LMOP listings with their releases. It leaves out every state fact and lists the
releases it left out with their notices. It doesn't say whether the two sources agree, because that is a fact about the
state's figure. Disposal is the total as filed, since carrying it to the state's date would give that date away.

An existing file can be replaced only if the current inputs reproduce every
byte for the same site at the file's recorded time. Choose a fresh path for
an annotated file, a newer card, or one whose original releases are absent
from the pinned inputs. The check keeps those files intact. If writing the
new card is interrupted, the earlier file is still whole.

## Register a forecast about a site

```bash
fwaste twin forecast register --index "$INDEX" --pin "$PIN" --run "$LEDGER" --record forecast.json --plan
```

The record names one site (`hh:<id>` or `lmop:<id>`), and its `cut` is the pin of the index it was made from. The plan
prints the commit command. Pass the mandate that allows it to both. If the commit is sent twice, or the same record goes
through `fwaste forecast register`, the ledger still holds one forecast.

A forecast of a single value is refused (`FWASTE-REF-230`). So is one to be scored by EPA's landfill filings after
reporting year 2023, which were not published (`FWASTE-REF-902`): name a state source instead. A state, a company or
"national" is not a site.

## What it does not tell you

A disagreement shows that the listed assumptions cannot all hold. It does not say which source is wrong, that a
landfill has room to sell, or who controls it today. A name is what a source printed on a date.

## Replay the installed twin

The synthetic pilot runs in a fresh directory with a Sim mandate. It uses no
operator files. Two listings point to a reporter with 120 metric tonnes in
2023. Assigning that reporter to either listing gives 240 tonnes linked in
total. Withholding the match leaves 120. The exercise also interrupts a
card replacement and closes the reply pipe on a real forecast registration.
The retry must leave one journal entry. The local sequence cannot support a
public prospective claim.

```bash
bash tests/e2e/bd-038/run.sh --registration
bash tests/e2e/bd-038/run.sh
```

The first command prints the proposed runner entry for `e2e:bd-038`.
The second runs the installed CLI test and checks all 43 observations.
To recheck saved responses with an installed `replay_steps` example, use
a new private directory for each run.

```bash
trial=$(mktemp -d)
mkdir -m 700 "$trial/captures"
export FWASTE_E2E_RUN_ID="local-038-$(date -u +%Y%m%dT%H%M%SZ)"
FWASTE_E2E_CAPTURE="$trial/captures" bash tests/e2e/bd-038/run.sh > "$trial/steps.jsonl"
replay_steps e2e:bd-038 "$FWASTE_E2E_RUN_ID" "$trial/captures" < "$trial/steps.jsonl"
```

Only an independent runner can approve and execute the registered
`fwaste-gaterun e2e bd-038` command for closure. It also requires the
forecast registry, authorization and source scenarios and both state
known answers. This drill establishes no national coverage or identity
accuracy.

## Check it against the archives

Use Python 3.11 or later and a matching `fwaste` binary. Supply the same
captures that built the file, in the same order. For the two-observation
example above, the first later capture uses `--swis` and `--swis-pin`.
Repeat `--later-swis DIR SHA256` for each subsequent one. Omit that flag
for a file with just one later capture.

```bash
python3 -I -B tools/decision_checks/test_state_cards.py
python3 -I -B -m unittest discover -s tests/e2e/bd-043
python3 -I -B tests/e2e/bd-043/state.py --index "$INDEX" --cards "$CARDS" \
  --swis "$SWIS" --swis-pin "$SWIS_PIN" --later-swis "$NEXT_SWIS" "$NEXT_SWIS_PIN"
python3 -I -B tests/e2e/bd-038/links.py --index "$INDEX"
```

The replay first checks the complete card file against the captures, including
excluded rows. It recomputes each comparison using exact fractions at each
admission, with zero and ten percent design allowances. It checks the preceding
second, the order of the investigation tasks, the site and set lookups, and
both kinds of point refusal and recovery. The transcript includes a lookup by
the name printed in a state record. Keep it private.

### Check the 57 California ownership comparisons

Use the same index and cards, and supply each later SWIS capture in order.
Omit both `--swis` pairs for the first edition. Keep the input filenames and
transcript private.

```bash
python3 -I -B -m unittest discover -s tests/e2e/bd-046
python3 -I -B tests/e2e/bd-046/owners.py --index "$INDEX" --cards "$CARDS" \
  --swis "$SWIS" "$SWIS_PIN" --swis "$NEXT_SWIS" "$NEXT_SWIS_PIN"
```

The replay checks every reporting parent and its share against the federal
index, then compares the owner and operator statements with each capture.
The original study included 57 open sites with an A or B link. Reporter
1004010 has activity records measured on different dates, so only 56 enter
the capacity comparison.

The historical figures need care. Of 41 agreements, 32 came from grouping
public bodies together. Five more sites had a name or brand signal, giving
the study's corrected 46 of 57. Looking only for a full name or a supported
brand prefix gives a signal at **15** sites. Neither count measures how
often two filings describe the same legal entity.
