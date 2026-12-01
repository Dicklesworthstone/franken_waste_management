# DRAFT: operator-data request (BD-136a, GATE-FIELD-02 checkpoint 1)

> **Status: draft for the owner, not sent.** The plan requires the request to go out on or before
> **2027-01-15**, as a dated, signed record. The first consented sample is due on or before **2027-04-11**.
> Consent, processing and retention terms need counsel before anything is admitted (OPEN-FIELD-2). If a date is
> missed, record the actual date; never hide it. Fill in the bracketed fields. Once the request is sent, keep the
> sent copy, its date and the recipient's acknowledgement as the checkpoint record.

---

**To:** [operator name, role]
**From:** [owner name], FrankenWaste
**Date:** [date sent, on or before 2027-01-15]
**Subject:** Request for a small, consented sample of operational records (read-only, minimized)

Dear [name],

FrankenWaste is an open-source simulator and decision-support project for the solid-waste business
(<https://github.com/Dicklesworthstone/franken_waste_management>). We test our models on public data, but some
questions can only be answered with real operating records. The main one is how tickets, routes, invoices and
landfill cells actually link together. We are asking whether you would share a **small, minimized sample** under
terms you set, so we can learn what your data can support before anyone claims it can do more.

**What we are asking for**
- One month of records from one site or one hauling district, in the exports you already produce:
  - **scale-house tickets:** ticket id, timestamp, gross/tare/net and units, material or waste profile code,
    truck id, and cell or placement area where recorded;
  - **telematics stops:** route id, stop sequence, timestamps and truck id;
  - **billing accounts:** account and invoice ids, service lines and billed units.
- The identifiers that link these records, as you hold them, including corrections and voids. We are studying
  how the records join: a load that combines many accounts, an invoice that covers many lifts, a ticket split
  across placements. Customer and driver identifiers can be replaced with consistent pseudonyms before the files
  leave you.
- File drops (CSV or your native export) through a channel you choose. We never ask for system access,
  credentials or any write capability.

**What we will not do**
- We will not combine your records with any other operator's data or with our public-data models. Your data stays
  in a separate compartment.
- We will not score, rank or evaluate drivers or individual employees.
- We will not publish your records or any figure that identifies your company, sites or customers without your
  written approval.
- We will not claim a financial result from the sample. It tells us what can be measured, not what anything is
  worth.

**What you get back**
- A *join report* on the sample: how completely tickets, routes, invoices and cells link; where they are
  ambiguous or missing; and which decisions the data can and cannot support.
- A one-month *ticket quickstart*: a mass balance, an airspace-burn estimate and a screen for possible revenue
  leakage. The leakage screen reports contrasts, not determinations.
- Every result comes as a verification bundle you can check independently.

**Terms**
Retention period, deletion on request, permitted uses and confidentiality will be set out in a short data-use
agreement before any file is transferred: [counsel to draft; OPEN-FIELD-2]. You can withdraw at any time, and we
will delete everything you sent and confirm the deletion in writing.

If this is of interest, a 30-minute call would be the best next step. We would like to receive a sample by
[date, on or before 2027-04-11].

With thanks,
[owner name]
[contact]
