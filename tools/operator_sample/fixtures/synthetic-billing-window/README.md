# Synthetic billing sample with later postings

This v4 package contains invented records only. It exercises the same five fixed
charge cases as `synthetic-billing`, with three observations posted after the
November service month: the $40 invoice, the −$10 credit and the −$5 refund.
Their explicit source knowledge times are also later. All eleven relationships
are known by December 1 at 01:31 UTC.

The service cohort is November 1 through December 1, 2026, with an exclusive
end. `billing_invoice_window` runs from November 1 through December 1 at 02:00
UTC, also with an exclusive end. The knowledge cut and extraction time are
December 1 at 02:00 UTC. The six invoice rows still count once each.

| Population | Result |
|---|---|
| Native November posting-month invoices | $198; matches the independent synthetic control |
| Later postings admitted only to billing | $40 invoice − $10 credit − $5 refund = $25 |
| All admitted invoice observations in the service cohort | $223, including the disputed and missing-service cases |
| Under-billing contrast | Expected $60, recorded $40; customer-direction candidate $20 |
| Over-billing contrast | Expected $40, recorded $70 − $10 − $5 = $55; operator-direction candidate $15 |
| Disputed clause | Expected $100, recorded $120; excluded from directional totals |
| Missing invoice / missing service | Unknown comparison, never an assumed zero |

The inspector reports three native and three supporting invoice observations.
All six have the default primary source role; the three later rows receive a
supporting projection disposition only because they were posted outside November.
Explicit source-marked reference copies would remain nonnumeric.
The supporting rows never enter the $198 native control. A known applicable
refund outside a shortened posting window blocks the affected candidate rather
than silently increasing it. Changing the window changes the manifest digest
and requires a newly reviewed authorization.

```sh
python3 -I tools/operator_sample/inspect_sample.py inspect \
  --manifest tools/operator_sample/fixtures/synthetic-billing-window/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-billing-window/authorization.json
```

Exit zero means inspection completed, including any findings. This sample is
not operator consent, source completeness, collected cash, financial lift or a
field-gate pass. The long-lived authorization is for these synthetic bytes only.
