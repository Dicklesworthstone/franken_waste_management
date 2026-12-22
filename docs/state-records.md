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

## Ask about a site

Set `INDEX`, `PIN`, `CARDS` and `CARDS_PIN` to the two files and their pins. The federal index comes from
`tools/decision_checks/site_index.py`.

```bash
fwaste site show 1000046 --set --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste set show remaining:hh:1000046 --members --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
fwaste owner show 1000046 --index "$INDEX" --pin "$PIN" --cards "$CARDS" --cards-pin "$CARDS_PIN"
```

`set show --members` lists each filed amount with its release, row, unit, date and notice, and the readings that
earlier captures gave. `owner show` takes a site or a name. A name must match a printed name in full, apart from
case, periods and commas. Longer names that contain it are listed separately and never merged.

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

## What it does not tell you

A disagreement shows that the listed assumptions cannot all hold. It does not say which source is wrong, that a
landfill has room to sell, or who controls it today. A name is what a source printed on a date.

## Check it against the archives

The replay recomputes every comparison from the releases with exact fractions, at two dates and two design bands. It
checks the order, both kinds of point refusal, and that every suggested command runs.

```bash
python3 -I -B tools/decision_checks/test_state_cards.py
python3 -I -B tests/e2e/bd-043/state.py --cards "$CARDS" --swis "$SWIS" --swis-pin "$SWIS_PIN"
```
