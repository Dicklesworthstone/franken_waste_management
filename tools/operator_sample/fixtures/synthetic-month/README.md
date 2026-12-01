# Synthetic operator month

Every identifier and record in this fixture is invented. It supplies no operator
consent, no real sample receipt, no financial evidence and no field-gate closure.
The unusually long authorization interval is **only for this synthetic test**.

The package contains 31 source rows across five CSV files. The authorization is
outside `package/`, as required by the inspector. The manifest and authorization
bind the exact shipped bytes; changing a file requires recalculating its digest
and obtaining a newly reviewed authorization for the changed manifest.

## Expected facts

- Seven ticket rows describe three effective active tickets: T1 is corrected from
  9 to 10 short tons; T2 contributes 20 short tons despite an exact duplicate row;
  T3 contributes 5 short tons; T4 is voided. Total: **35 short tons**, or
  **31,751,465,900,000 micrograms**.
- Four invoice lines contain 100.00 + 50.00 - 10.00 + 25.00 USD = **165.00 USD**.
  The negative credit is retained. These are billed amounts, not collections.
- Direct stop/ticket links are S1–T1, S2–T1, S2–T2 and S3–T2. They form a genuine
  many-to-many graph. S4 has two inferred candidates, T2 and T3, and no direct
  match. Candidate links do not become authoritative custody allocations.
- T1 has two placement links with separately recorded synthetic weights of 6 and
  4 short tons; T2 has one 20-short-ton placement. T3 has no placement link.
- Placement comparison therefore has two `RecordedAmountsAgree` components
  (10 and 20 short tons) and one `IncompleteObservations` component for T3's
  recorded 5 short tons. The unmatched ticket's difference is null, not a claim
  that 5 tons vanished. All conservation and airspace claims remain false.
- One invoice line covers two stops, one stop has both a charge and credit link,
  and I4 has no service link. Joining these tables must not multiply ticket mass
  or invoice amounts.

The mapped defaults are facts of this invented scenario. A real source default
such as lane, scale class or tare method requires operator confirmation for the
specific population; it must not be guessed to make a file pass.

## Run

From the repository root:

```sh
python3 -I tools/operator_sample/inspect_sample.py verify \
  --manifest tools/operator_sample/fixtures/synthetic-month/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-month/authorization.json
```

`inspect` accepts the same arguments. Exit
zero means that the command completed. Findings, missing joins and unsupported
decisions remain in the report; all gate and no-claim flags stay false.
