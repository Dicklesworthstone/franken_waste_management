# Synthetic fixed-charge billing sample

This v3 package is entirely synthetic. It demonstrates the executable
fixed-charge slice of BD-070 / BD-071 / BD-136. It is not real operator data,
consent, a gate record, or proof of collected cash.

The month is November 2026, with evidence known by December 1. Five supporting
clauses became effective in October. The 27 CSV records comprise five clauses,
five actual service records, six invoice lines and eleven explicit relationships.
All charges use reviewed synthetic fixed rates in USD per roll-off pull.

| Case | Service calculation | Signed invoice observations | Expected result |
|---|---|---|---|
| Under-billed | (2 + 1) pulls × $20 = $60 | $40 | `CustomerOwesCandidate`, difference −$20 |
| Over-billed | 2 pulls × $20 = $40 | $70 − $10 credit − $5 refund = $55 | `OperatorOwesCandidate`, difference +$15 |
| Disputed | 4 pulls × $25 = $100 | $120 | `Disputed`; +$20 excluded from candidate totals |
| No invoice observed | 2 pulls × $12 = $24 | Unknown | `IncompleteEvidence`; difference is null |
| No service observed | Unknown | $8 | `IncompleteEvidence`; difference is null |

The invoice control total is $223. Candidate totals are $20 in the customer
direction and $15 in the operator direction; neither is a recovery or an
entitlement determination. There is no netting between accounts or directions.
Each native occurrence counts once, regardless of link multiplicity.

Run from the repository root:

```sh
python3 -I tools/operator_sample/inspect_sample.py verify \
  --manifest tools/operator_sample/fixtures/synthetic-billing/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-billing/authorization.json

python3 -I tools/operator_sample/inspect_sample.py inspect \
  --manifest tools/operator_sample/fixtures/synthetic-billing/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-billing/authorization.json
```

Read `report.billing_comparison`. Exit zero means inspection completed; it does
not accept a sample or validate its completeness. The supplied authorization is
outside the package and binds its exact manifest bytes. Its long expiry exists
only to keep this synthetic test runnable; real retention and authorization must
follow the operator's reviewed terms.
