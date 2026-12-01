#!/usr/bin/env python3
"""P01-FQ-value-levers: Fermi model of decision-lever value for archetypes FL-1, FL-2, FL-6.

Pure stdlib. Run:  python3 -I fermi_levers.py <outdir>
Deterministic (fixed seed). Every input is a stated range; 'lu' = log-uniform, 'un' = uniform.
Output quantity per lever = Delta $/yr: cash-converted improvement of a better decision policy over a
competent-but-unoptimised baseline. It is NOT the cost pool the lever acts on. Ranges are p10..p90 of
independent draws from the stated input ranges; the inputs are mostly illustrative (see raw output).
Input provenance tags used in comments: E### = MOR_CASE row; V = verified on the web 2026-11-30 (URL in
raw output); H = HYPOTHESIS range chosen by this pass (no evidence row); D = derived here.
"""
import csv
import math
import os
import random
import sys

SEED = 20261130
NDRAW = 20000


def lu(lo, hi):
    return ("lu", float(lo), float(hi))


def un(lo, hi):
    return ("un", float(lo), float(hi))


def draw(spec, r):
    k, lo, hi = spec
    if lo == hi:
        return lo
    if k == "lu":
        return math.exp(r.uniform(math.log(lo), math.log(hi)))
    return r.uniform(lo, hi)


def mid(spec):
    k, lo, hi = spec
    return math.sqrt(lo * hi) if k == "lu" else 0.5 * (lo + hi)


def DF(T, r, g):
    """Real discount factor for a value realised T years out whose real price grows at g."""
    return ((1.0 + g) / (1.0 + r)) ** T


def annuity_sum(T, n, r, g):
    """sum_{t=T}^{T+n-1} q^t with q=(1+g)/(1+r); n may be fractional."""
    q = (1.0 + g) / (1.0 + r)
    return q ** T * (1.0 - q ** n) / (1.0 - q)


# --------------------------------------------------------------------------------------------
# Archetype base inputs (shared within a draw across all levers of that archetype)
# --------------------------------------------------------------------------------------------
BASE = {
    "FL-1": {
        "R": lu(150e6, 300e6),          # revenue, MO definition
        "routes": lu(100, 200),         # MO definition
        "days": un(250, 300),           # route-days per route-year (H)
        "crd": lu(900, 1400),           # route-day cost before disposal (E109/E118 $110-115/h x 8-12 h; D build-up)
        "coll_share": un(0.65, 0.80),   # collection share of revenue (H; WCN service-line mix E101/DR1:58)
        "t_rd": lu(12, 25),             # tons per route-day (H)
        "intake": lu(0.5e6, 1.5e6),     # landfill tons/yr, MO definition
        "auf": un(0.55, 0.80),          # in-place t/cy incl. cover (E122/E123 0.40-0.70; R3 TX 944 lb/cy)
        "T": lu(8, 40),                 # remaining life, yr (H; E119 WM ~38 weighted)
        "m": lu(14, 32.5),              # end-of-life contribution per cy (E123)
        "r": un(0.05, 0.08),            # real discount rate (H)
        "g": un(0.0, 0.02),             # real growth of airspace value (H)
        "wip_mt": lu(8, 35),            # waste in place, Mt (H)
    },
    "FL-2": {
        "intake": lu(0.8e6, 1.2e6),     # ~1 Mt/yr, MO definition
        "tip": lu(40, 85),              # $/t; TX avg 45.15 (R3 Vd), EREF 2024 62.28 (2nd-hand, V-search), NE 84.44
        "auf": un(0.55, 0.80),
        "T": lu(5, 40),
        "m": lu(14, 32.5),
        "r": un(0.05, 0.08),
        "g": un(0.0, 0.02),
        "wip_mt": lu(10, 40),
    },
    "FL-6": {
        "R": lu(9.47e9, 25.2e9),        # WCN 2025 .. WM 2025 (E101-E103; DR1:38)
        "coll_rev": lu(6.75e9, 15.42e9),# WCN 2025 gross collection service lines .. WM 2025 collection (DR1:58, E102)
        "rev_per_route": lu(0.8e6, 1.3e6),  # $/route-yr (H; Casella ~$0.9M/front-line truck D from E134+DR1:38)
        "days": un(250, 300),
        "crd": lu(900, 1400),
        "t_rd": lu(12, 25),
        "cy_yr": lu(86e6, 170e6),       # Republic 86 M cy (E120) .. WM 127.7 Mt / ~0.75 t/cy (E119, D)
        "auf": un(0.60, 0.80),
        "s_short": un(0.08, 0.20),      # share of airspace use at short-life sites (E119/R3: 24 of 253 WM sites 0-5 yr)
        "T_short": lu(3, 10),
        "T_long": lu(30, 60),           # E119 ~38 yr; R3 Republic avg 56 yr
        "m": lu(14, 32.5),
        "r": un(0.05, 0.08),
        "g": un(0.0, 0.02),
        "ebitda": lu(2.5e9, 7.5e9),     # normaliser only (Republic R&W adj. EBITDA 4.94B, E103) (H range)
    },
}


def vcy(x):
    """PV scarcity value of one cy saved today ($/cy)."""
    if "s_short" in x.keys_avail:
        return x["m"] * (x["s_short"] * DF(x["T_short"], x["r"], x["g"])
                         + (1 - x["s_short"]) * DF(x["T_long"], x["r"], x["g"]))
    return x["m"] * DF(x["T"], x["r"], x["g"])


class Rec(dict):
    """dict that records which keys a lever reads (for one-at-a-time swings)."""

    def __init__(self, *a, **k):
        super().__init__(*a, **k)
        self.used = set()
        self.keys_avail = set(self.keys())

    def __getitem__(self, k):
        self.used.add(k)
        return dict.__getitem__(self, k)


def tons_coll(x):
    if "routes" in x.keys_avail:
        return x["routes"] * x["days"] * x["t_rd"]
    return x["coll_rev"] / x["rev_per_route"] * x["days"] * x["t_rd"]


def routes(x):
    return x["routes"] if "routes" in x.keys_avail else x["coll_rev"] / x["rev_per_route"]


def coll_rev(x):
    return x["R"] * x["coll_share"] if "coll_share" in x.keys_avail else x["coll_rev"]


# --------------------------------------------------------------------------------------------
# Levers: id, name, clock, overlap flag, {archetype: (extra input specs, f(x) -> $/yr)}
# --------------------------------------------------------------------------------------------
LEVERS = []


def lever(lid, name, clock, overlaps=None, unit=None):
    def deco(fn):
        LEVERS.append(dict(id=lid, name=name, clock=clock, overlaps=overlaps, unit=unit, per=fn()))
        return fn
    return deco


@lever("L01", "Route density/balancing + disposal-trip scheduling", "Day->Month",
       unit="$/route-day removed = crd")
def _():
    f = lambda x: routes(x) * x["days"] * x["crd"] * x["f_rd"]
    return {"FL-1": ({"f_rd": lu(0.01, 0.05)}, f),   # E138 -4% paid h; 1 truck of 80 = 1.25% (H)
            "FL-6": ({"f_rd": lu(0.003, 0.02)}, f)}  # majors already run routing (E134) (H)


@lever("L02", "Payload: weight vs volume (fill to binding constraint)", "Event->Year", overlaps="L01")
def _():
    f = lambda x: tons_coll(x) * (x["rt_h"] * x["Hc"] / x["payload"]) * x["gain"]
    sp = {"rt_h": lu(0.75, 1.5), "Hc": lu(100, 130), "payload": lu(8, 12), "gain": lu(0.02, 0.06)}
    return {"FL-1": (sp, f), "FL-6": (dict(sp, gain=lu(0.01, 0.03)), f)}


@lever("L03", "Fleet sizing and spare ratio", "Month->Year")
def _():
    f = lambda x: routes(x) * x["dspare"] * x["charge"]
    return {"FL-1": ({"dspare": lu(0.01, 0.04), "charge": lu(45e3, 95e3)}, f),  # E111 $354-537k x CRF (H)
            "FL-6": ({"dspare": lu(0.005, 0.02), "charge": lu(45e3, 95e3)}, f)}


@lever("L04", "Maintenance (preventive/predictive; uptime)", "Day->Year")
def _():
    f = lambda x: coll_rev(x) * x["mshare"] * x["fm"]
    return {"FL-1": ({"mshare": lu(0.07, 0.11), "fm": lu(0.03, 0.10)}, f),     # E114 9% weight
            "FL-6": ({"mshare": lu(0.07, 0.11), "fm": lu(0.01, 0.05)}, f)}


@lever("L05a", "Fuel efficiency (idle, routing, spec)", "Day->Year", overlaps="L01")
def _():
    f = lambda x: coll_rev(x) * x["fshare"] * x["ff"]
    sp = {"fshare": lu(0.04, 0.07), "ff": lu(0.02, 0.05)}  # E114 4% weight; E221 diesel $5.695
    return {"FL-1": (sp, f), "FL-6": (sp, f)}


@lever("L05b", "Fuel-type transition (diesel->CNG/RNG or BEV); SIGN UNCERTAIN", "Year->Decade")
def _():
    f = lambda x: x["n_conv"] * x["d_truck"]
    return {"FL-1": ({"n_conv": lu(20, 150), "d_truck": un(-15e3, 20e3)}, f),   # H
            "FL-6": ({"n_conv": lu(1500, 8000), "d_truck": un(-15e3, 20e3)}, f)}


@lever("L06a", "Overtime control (subset of L01)", "Day->Week", overlaps="L01")
def _():
    f = lambda x: routes(x) * x["ot"] * x["fot"]
    sp = {"ot": lu(10e3, 25e3), "fot": lu(0.10, 0.25)}  # E138 $1.2M/80 routes = $15k
    return {"FL-1": (sp, f), "FL-6": (dict(sp, fot=lu(0.03, 0.10)), f)}


@lever("L06b", "Safety, claims and insurance cost", "Event->Year")
def _():
    f = lambda x: x["R"] * x["risk"] * x["fr"]
    return {"FL-1": ({"risk": lu(0.02, 0.05), "fr": lu(0.05, 0.20)}, f),   # H (no evidence row)
            "FL-6": ({"risk": lu(0.02, 0.05), "fr": lu(0.02, 0.08)}, f)}


@lever("L06c", "Crew-size automation (rear-load -> one-driver ASL)", "Year->Decade")
def _():
    f = lambda x: x["n_asl"] * (x["helper"] - x["prem"])
    sp = {"helper": lu(55e3, 75e3), "prem": lu(5e3, 20e3)}  # E113 wage x load (H)
    return {"FL-1": (dict(sp, n_asl=lu(5, 30)), f), "FL-6": (dict(sp, n_asl=lu(50, 500)), f)}


@lever("L07", "Customer pricing with churn geography", "Month->Year")
def _():
    f = lambda x: coll_rev(x) * (1 - x["muni"]) * x["churn"] * x["dremov"] * x["adopt"]
    sp = {"muni": un(0.20, 0.45), "churn": lu(0.02, 0.06), "dremov": un(0.20, 0.50), "adopt": un(1.0, 1.0)}
    return {"FL-1": (sp, f), "FL-6": (dict(sp, adopt=un(0.3, 0.7)), f)}  # E116 mechanism


@lever("L08", "Revenue assurance (leakage, surcharges, overage, contamination fees)", "Event->Month")
def _():
    f1 = lambda x: x["R"] * x["leak"] - x["run"]
    f2 = lambda x: x["intake"] * x["tip"] * x["leak"] - x["run"]
    return {"FL-1": ({"leak": lu(0.0025, 0.01), "run": un(80e3, 80e3)}, f1),   # E137
            "FL-2": ({"leak": lu(0.001, 0.005), "run": un(40e3, 80e3)}, f2),   # H (scale-house)
            "FL-6": ({"leak": lu(0.0005, 0.003), "run": lu(2e6, 10e6)}, f1)}


@lever("L09", "Transfer and long-haul routing (outlet choice, trailer fill)", "Day->Year")
def _():
    f = lambda x: tons_coll(x) * x["xs"] * x["dxt"]
    return {"FL-1": ({"xs": un(0.2, 0.6), "dxt": lu(0.5, 3.0)}, f),    # E118 table spread
            "FL-6": ({"xs": un(0.3, 0.6), "dxt": lu(0.3, 2.0)}, f)}


@lever("L10", "Internalization (own vs third-party outlet per ton)", "Month->Decade")
def _():
    # benefit/ton = external tip - opex - cell&closure - airspace scarcity/auf  (E125 structure)
    def f(x):
        ben = x["tip_ext"] - x["opex"] - x["cc"] - vcy(x) / x["auf"]
        return tons_coll(x) * x["drate"] * abs(ben)
    sp = {"tip_ext": lu(45, 85), "opex": lu(10, 20), "cc": lu(9.5, 16)}  # cc: E120 D $9.5-12.8/t; E122 $11-16/t
    return {"FL-1": (dict(sp, drate=lu(0.02, 0.10)), f), "FL-6": (dict(sp, drate=lu(0.005, 0.03)), f)}


@lever("L11", "Landfill compaction (AUF), cover/ADC, settlement recovery", "Day->Decade")
def _():
    f1 = lambda x: x["intake"] / x["auf"] * x["fc"] * vcy(x)
    f6 = lambda x: x["cy_yr"] * x["fc"] * vcy(x)
    return {"FL-1": ({"fc": lu(0.02, 0.08)}, f1), "FL-2": ({"fc": lu(0.02, 0.08)}, f1),
            "FL-6": ({"fc": lu(0.005, 0.03)}, f6)}


@lever("L12", "Cell sequencing and construction timing", "Year->Decade")
def _():
    f1 = lambda x: x["intake"] / x["auf"] * x["cellc"] * x["defer"] * x["r"]
    f6 = lambda x: x["cy_yr"] * x["cellc"] * x["defer"] * x["r"]
    sp = {"cellc": lu(6, 12), "defer": un(0.25, 1.0)}  # E122 $8/cy
    return {"FL-1": (sp, f1), "FL-2": (sp, f1), "FL-6": (dict(sp, defer=un(0.1, 0.5)), f6)}


@lever("L13", "Airspace pricing and special-waste acceptance", "Event->Decade")
def _():
    def f(x):
        dcy = 1.0 / x["rho_sw"] - 1.0 / x["rho_msw"]
        tons = x["intake"] if "intake" in x.keys_avail else x["cy_yr"] * x["auf"]
        return tons * x["s_sw"] * dcy * vcy(x) * x["cap"]
    sp = {"s_sw": un(0.10, 0.30), "rho_sw": un(0.35, 0.50), "rho_msw": un(0.60, 0.75), "cap": un(0.2, 0.6)}
    return {"FL-1": (sp, f), "FL-2": (sp, f), "FL-6": (dict(sp, cap=un(0.1, 0.4)), f)}  # E123/E124


@lever("L13b", "Gate-rate (third-party tip) pricing vs volume retention, per firm", "Month->Year")
def _():
    f = lambda x: x["ext_lf_rev"] * x["gp"]
    f2 = lambda x: x["intake"] * x["tip"] * x["gp"]
    return {"FL-1": ({"ext_lf_rev": lu(15e6, 60e6), "gp": lu(0.005, 0.03)}, f),   # H; E126 mechanism
            "FL-2": ({"gp": lu(0.005, 0.03)}, f2),
            "FL-6": ({"ext_lf_rev": lu(1.0e9, 3.78e9), "gp": lu(0.003, 0.015)}, f)}  # WCN ~1B/yr .. WM 3.78B (E101/E102)


@lever("L14", "Expansion permits (PV of option, not per-year)", "Decade(s)")
def _():
    def f1(x):
        cy = x["intake"] / x["auf"]
        n = x["E_cy"] / cy
        return x["p_ok"] * x["mnet"] * cy * annuity_sum(x["T"], n, x["r"], x["g"]) - x["permit"]
    def f6(x):
        n = x["E_cy"] / x["cy_exp"]
        return x["p_ok"] * x["mnet"] * x["cy_exp"] * annuity_sum(x["T_exp"], n, x["r"], x["g"]) - x["permit"]
    sp = {"E_cy": lu(10e6, 50e6), "p_ok": un(0.3, 0.9), "mnet": lu(10, 25), "permit": lu(2e6, 15e6)}
    return {"FL-1": (sp, f1), "FL-2": (sp, f1),
            "FL-6": ({"E_cy": lu(144e6, 155e6), "cy_exp": lu(10e6, 25e6), "T_exp": lu(5, 30),  # R3 2.9
                      "p_ok": un(0.5, 0.9), "mnet": lu(10, 25), "permit": lu(20e6, 150e6)}, f6)}


@lever("L15a", "LFG collection efficiency / wellfield uptime", "Day->Year")
def _():
    f = lambda x: x["wip_mt"] * x["gen"] * x["deta"] * x["netv"]
    sp = {"gen": lu(40e3, 90e3),   # MMBtu CH4/yr per Mt WIP; LMOP 432,000 cfd/Mt x 50% CH4 -> ~79,800 (V, D)
          "deta": lu(0.02, 0.06), "netv": lu(5, 25)}
    f6 = lambda x: x["re_rev"] * x["rel"] * x["ft"]
    return {"FL-1": (sp, f), "FL-2": (sp, f),
            "FL-6": ({"re_rev": lu(250e6, 478e6), "rel": lu(0.03, 0.08), "ft": un(0.6, 0.9)}, f6)}  # E102


@lever("L15b", "RNG attribute placement/offtake share (if RNG project exists)", "Month->Year")
def _():
    # delivered MMBtu per Mt WIP: LMOP 433,700 GGE/yr x 0.114 MMBtu/GGE ~ 49,400 (V, D)
    # RINs per MMBtu (LHV) = 1e6/77,000 = 12.99 (RFS equivalence; FACT[U])
    f = lambda x: x["wip_mt"] * x["deliv"] * 12.99 * x["d3"] * x["dshare"]
    sp = {"deliv": lu(35e3, 55e3), "d3": lu(1.0, 3.0), "dshare": lu(0.05, 0.20)}  # CWC 2024 1.61, 2025 1.91 (V)
    f6 = lambda x: x["re_rev"] * x["att_frac"] * x["dshare"]
    return {"FL-1": (sp, f), "FL-2": (sp, f),
            "FL-6": ({"re_rev": lu(250e6, 478e6), "att_frac": un(0.5, 0.8), "dshare": lu(0.03, 0.10)}, f6)}


@lever("L16", "Leachate generation and disposal cost", "Day->Decade")
def _():
    f = lambda x: x["gal"] * x["cpg"] * x["fl"]
    sp = {"gal": lu(4e6, 80e6),     # H: 50-150 ac x 200-1,500 gal/ac/d
          "cpg": lu(0.02, 0.20),    # trade press: $0.01 POTW .. $0.20 offsite (V-search, secondary)
          "fl": lu(0.10, 0.30)}
    f6 = lambda x: x["gal"] * x["cy_yr"] / 1.5e6 * x["cpg"] * x["fl"]
    return {"FL-1": (sp, f), "FL-2": (sp, f), "FL-6": (dict(sp, fl=lu(0.05, 0.20)), f6)}


@lever("L17", "Closure/post-closure funding and FA instruments", "Year->Decades")
def _():
    f = lambda x: x["fa"] * x["fdiff"]
    f6 = lambda x: 114e6 / x["acc_r"] * x["fdiff"]  # E120 accretion $114M -> liability D
    return {"FL-1": ({"fa": lu(20e6, 80e6), "fdiff": lu(0.002, 0.01)}, f),
            "FL-2": ({"fa": lu(20e6, 80e6), "fdiff": lu(0.002, 0.01)}, f),
            "FL-6": ({"acc_r": un(0.05, 0.07), "fdiff": lu(0.001, 0.005)}, f6)}


@lever("L18", "MRF yield/residue and processing-fee contracts", "Day->Year")
def _():
    f = lambda x: x["mrf_t"] * x["dres"] * (x["cval"] + x["dval"])
    sp = {"mrf_t": lu(40e3, 150e3), "dres": lu(0.01, 0.04), "cval": lu(60, 140), "dval": lu(40, 70)}
    # cval: R3 Nov-2026 OCC $93/t, mixed paper $35-40/t (secondary); blend H
    return {"FL-1": (sp, f), "FL-6": (dict(sp, mrf_t=lu(6e6, 15e6), dres=lu(0.005, 0.02)), f)}


@lever("L19", "Scrap metal recovery and sale (UBC eddy current; ferrous)", "Day->Month")
def _():
    def f(x):
        al = x["mrf_t"] * x["al_sh"] * x["dcap_al"] * x["p_al"]
        fe = x["thru"] * x["fe_sh"] * x["dcap_fe"] * x["p_fe"]
        return al + fe
    sp = {"mrf_t": lu(40e3, 150e3), "al_sh": lu(0.006, 0.015), "dcap_al": lu(0.03, 0.10), "p_al": lu(1100, 1800),
          "thru": lu(0.2e6, 0.8e6), "fe_sh": lu(0.003, 0.01), "dcap_fe": lu(0.1, 0.3), "p_fe": lu(80, 200)}
    sp2 = dict(sp, mrf_t=un(0, 0), thru=lu(0.8e6, 1.2e6))
    sp6 = dict(sp, mrf_t=lu(6e6, 15e6), thru=lu(15e6, 40e6), dcap_al=lu(0.01, 0.05), dcap_fe=lu(0.05, 0.2))
    return {"FL-1": (sp, f), "FL-2": (sp2, f), "FL-6": (sp6, f)}


@lever("L20", "Municipal contract bidding and escalators", "Year->Decade")
def _():
    f = lambda x: coll_rev(x) * x["muni"] * x["gm"]
    sp = {"muni": un(0.20, 0.45), "gm": lu(0.005, 0.02)}  # E114 basket vs CPI gap (H)
    return {"FL-1": (sp, f), "FL-6": (dict(sp, gm=lu(0.003, 0.01)), f)}


@lever("L21", "M&A tuck-ins (selection, price, synergy realisation)", "Quarter->Decade")
def _():
    f = lambda x: x["acq_rev"] * x["mg"] * x["syn"]
    sp = {"acq_rev": lu(5e6, 40e6), "mg": un(0.15, 0.25), "syn": lu(0.05, 0.30)}  # DR1:421-428 31% upper
    return {"FL-1": (sp, f), "FL-6": (dict(sp, acq_rev=lu(150e6, 1.5e9)), f)}


ARCH = ["FL-1", "FL-2", "FL-6"]


def pct(v, p):
    v = sorted(v)
    i = (len(v) - 1) * p
    lo, hi = int(math.floor(i)), int(math.ceil(i))
    return v[lo] + (v[hi] - v[lo]) * (i - lo)


def run(outdir):
    os.makedirs(outdir, exist_ok=True)
    rng = random.Random(SEED)
    # per-draw shared base samples
    results = {(L["id"], a): [] for L in LEVERS for a in ARCH if a in L["per"]}
    vcy_s = {a: [] for a in ARCH}
    ben_neg = {a: 0 for a in ARCH}
    for _ in range(NDRAW):
        base = {a: {k: draw(s, rng) for k, s in BASE[a].items()} for a in ARCH}
        for a in ARCH:
            x = Rec(base[a])
            vcy_s[a].append(vcy(x))
        for L in LEVERS:
            for a, (sp, f) in L["per"].items():
                x = Rec(base[a])
                for k, s in sp.items():
                    dict.__setitem__(x, k, draw(s, rng))
                x.keys_avail = set(x.keys())
                val = f(x)
                results[(L["id"], a)].append(val)
                if L["id"] == "L10":
                    ben = x["tip_ext"] - x["opex"] - x["cc"] - vcy(x) / x["auf"]
                    if ben < 0:
                        ben_neg[a] += 1

    rows = []
    for L in LEVERS:
        for a, (sp, f) in L["per"].items():
            specs = dict(BASE[a])
            specs.update(sp)
            xc = Rec({k: mid(s) for k, s in specs.items()})
            central = f(xc)
            used = sorted(xc.used)
            swings = []
            for k in used:
                s = specs[k]
                if s[1] == s[2]:
                    continue
                vals = []
                for end in (s[1], s[2]):
                    xx = Rec({kk: mid(ss) for kk, ss in specs.items()})
                    dict.__setitem__(xx, k, end)
                    vals.append(f(xx))
                swings.append((abs(vals[1] - vals[0]), k))
            swings.sort(reverse=True)
            tot = sum(sw for sw, _ in swings) or 1.0
            dom = "; ".join(f"{k}({sw / tot:.0%})" for sw, k in swings[:3])
            v = results[(L["id"], a)]
            rows.append(dict(lever=L["id"], name=L["name"], clock=L["clock"], arch=a,
                             overlaps=L["overlaps"] or "", p10=pct(v, 0.10), p50=pct(v, 0.50),
                             p90=pct(v, 0.90), central=central, dominant=dom))

    with open(os.path.join(outdir, "lever_table.csv"), "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()))
        w.writeheader()
        for r_ in rows:
            w.writerow(r_)

    # Rank robustness: P(lever is top) per archetype among non-overlapping per-year levers
    excl = {"L02", "L05a", "L06a", "L14", "L05b"}  # overlapping, PV-not-per-year, or sign-uncertain
    rank_rows = []
    variants = [(a, "with_L15b") for a in ARCH] + [(a, "no_RNG_project") for a in ARCH]
    for a, variant in variants:
        ids = [L["id"] for L in LEVERS if a in L["per"] and L["id"] not in excl
               and not (variant == "no_RNG_project" and L["id"] == "L15b")]
        top = {i: 0 for i in ids}
        top3 = {i: 0 for i in ids}
        sums_c, sums_l = [], []
        coll_side = {"L01", "L03", "L04", "L06b", "L06c", "L07", "L08", "L09", "L10", "L20", "L21"}
        for d in range(NDRAW):
            vals = sorted(((results[(i, a)][d], i) for i in ids), reverse=True)
            top[vals[0][1]] += 1
            for _, i in vals[:3]:
                top3[i] += 1
            sums_c.append(sum(results[(i, a)][d] for i in ids if i in coll_side))
            sums_l.append(sum(results[(i, a)][d] for i in ids if i not in coll_side))
        tag = f"{a}|{variant}"
        for i in ids:
            rank_rows.append(dict(arch=tag, lever=i, p_top=top[i] / NDRAW, p_top3=top3[i] / NDRAW))
        rank_rows.append(dict(arch=tag, lever="SUM_collection_commercial_side_p10/p50/p90",
                              p_top=f"{pct(sums_c, .1):.3g}/{pct(sums_c, .5):.3g}/{pct(sums_c, .9):.3g}",
                              p_top3=""))
        rank_rows.append(dict(arch=tag, lever="SUM_landfill_energy_materials_side_p10/p50/p90",
                              p_top=f"{pct(sums_l, .1):.3g}/{pct(sums_l, .5):.3g}/{pct(sums_l, .9):.3g}",
                              p_top3=""))
        share = sorted(sl / (sc + sl) if (sc + sl) > 0 else 0 for sc, sl in zip(sums_c, sums_l))
        rank_rows.append(dict(arch=tag, lever="landfill_side_share_p10/p50/p90",
                              p_top=f"{pct(share, .1):.2f}/{pct(share, .5):.2f}/{pct(share, .9):.2f}",
                              p_top3=""))
    # Value vs shadow-measurability (grades assigned by hand in the raw output; H=3 M=2 L=1 N=0)
    SGRADE = {"L01": 3, "L03": 2, "L04": 2, "L06b": 2, "L06c": 2, "L07": 1.5, "L08": 3, "L09": 3,
              "L10": 2, "L11": 2, "L12": 1, "L13": 1, "L13b": 1.5, "L14": 0, "L15a": 3, "L15b": 1,
              "L16": 2, "L17": 1, "L18": 2, "L19": 2, "L20": 1, "L21": 1}

    def spearman(xs, ys):
        def rk(v):
            o = sorted(range(len(v)), key=lambda i: v[i])
            r_ = [0.0] * len(v)
            i = 0
            while i < len(o):
                j = i
                while j + 1 < len(o) and v[o[j + 1]] == v[o[i]]:
                    j += 1
                for k in range(i, j + 1):
                    r_[o[k]] = (i + j) / 2.0
                i = j + 1
            return r_
        rx, ry = rk(xs), rk(ys)
        mx, my = sum(rx) / len(rx), sum(ry) / len(ry)
        cov = sum((a_ - mx) * (b_ - my) for a_, b_ in zip(rx, ry))
        vx = math.sqrt(sum((a_ - mx) ** 2 for a_ in rx))
        vy = math.sqrt(sum((b_ - my) ** 2 for b_ in ry))
        return cov / (vx * vy)

    crf30 = 0.06 / (1 - 1.06 ** -30)
    for a in ARCH:
        xs, ys = [], []
        for r_ in rows:
            if r_["arch"] == a and r_["lever"] in SGRADE:
                v = r_["p50"] * (crf30 if r_["lever"] == "L14" else 1.0)
                xs.append(v)
                ys.append(SGRADE[r_["lever"]])
        rank_rows.append(dict(arch=a, lever=f"spearman(p50 value incl L14 annuity, shadow grade) n={len(xs)}",
                              p_top=f"{spearman(xs, ys):.2f}", p_top3=""))
    with open(os.path.join(outdir, "rank_robustness.csv"), "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=["arch", "lever", "p_top", "p_top3"])
        w.writeheader()
        for r_ in rank_rows:
            w.writerow(r_)

    # Airspace PV table and E124 sign flip
    with open(os.path.join(outdir, "airspace_pv.csv"), "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["T_years", "r_minus_g", "Vcy_at_m32.5", "Vcy_at_m14", "DF"])
        for T in (3, 5, 7, 10, 15, 20, 30, 38, 56):
            for rg in (0.03, 0.05, 0.07):
                d = (1 / (1 + rg)) ** T
                w.writerow([T, rg, round(32.5 * d, 2), round(14 * d, 2), round(d, 3)])

    with open(os.path.join(outdir, "e124_signflip.csv"), "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["r_real", "g_real", "T_life_no_contract", "PV_contract_contrib_$M", "PV_opportunity_$M",
                    "NPV_$M"])
        for r_, g_ in ((0.05, 0.0), (0.06, 0.0), (0.06, 0.02), (0.08, 0.0), (0.08, 0.02)):
            pvc = sum(4.5e6 / (1 + r_) ** t for t in range(1, 6))
            for T in (5, 6.7, 10, 13, 15, 20, 30, 40):
                pvo = 1.25e6 * 32.0 * DF(T, r_, g_)
                w.writerow([r_, g_, T, round(pvc / 1e6, 2), round(pvo / 1e6, 2), round((pvc - pvo) / 1e6, 2)])
        # break-even T*
        w.writerow([])
        w.writerow(["r_real", "g_real", "T_star_breakeven_years"])
        for r_, g_ in ((0.05, 0.0), (0.06, 0.0), (0.06, 0.02), (0.08, 0.0), (0.08, 0.02)):
            pvc = sum(4.5e6 / (1 + r_) ** t for t in range(1, 6))
            q = (1 + g_) / (1 + r_)
            Tstar = math.log(pvc / 40e6) / math.log(q)
            w.writerow([r_, g_, round(Tstar, 1)])

    # Cross-checks / derived anchors
    with open(os.path.join(outdir, "derived_anchors.txt"), "w") as fh:
        p = lambda *a: print(*a, file=fh)
        p("E120 Republic: depletion+amort $547M / 86M cy =", round(547 / 86, 2), "$/cy;",
          "accretion $114M / 86M cy =", round(114 / 86, 2), "$/cy")
        for auf in (0.60, 0.65, 0.75):
            p(f"  combined {(547 + 114) / 86:.2f} $/cy at {auf} t/cy = {(547 + 114) / 86 / auf:.2f} $/t")
        p("E120 net book $5.083B / 5.027B cy =", round(5.083 / 5.027, 3), "$/cy (book ratio)")
        p("  implied undepleted cost if depletion rate uniform: 5.027B cy x", round(547 / 86, 2), "=",
          round(5.027 * 547 / 86, 1), "$B vs net book 5.083 $B (HYPOTHESIS: rate uniform; $547M incl. amort.)")
        p("E122 cell $40M/5.0M cy =", 8.0, "$/cy ->", [round(8 / a, 2) for a in (0.5, 0.6, 0.7)], "$/t")
        p("Republic accretion-implied liability at 5-7%:", round(114 / 0.07), "-", round(114 / 0.05), "$M")
        p("LMOP: 432,000 cfd LFG x 50% CH4 x 365 x 1,012 Btu/cf =",
          round(432000 * 0.5 * 365 * 1012 / 1e6), "MMBtu/yr per Mt MSW (HHV, generated-for-use)")
        p("LMOP: 433,700 GGE/yr x 0.114 MMBtu/GGE =", round(433700 * 0.114), "MMBtu/yr (LHV, delivered CNG)")
        rins = 433700 * 0.114e6 / 77000
        p("  RINs per Mt WIP per yr =", round(rins), "; at D3 $1.61/$1.91/$2.40 ->",
          [round(rins * d / 1e6, 2) for d in (1.61, 1.91, 2.40)], "$M/yr gross")
        p("  gross D3 $/MMBtu at $1.61/$1.91/$2.40:", [round(12.99 * d, 1) for d in (1.61, 1.91, 2.40)],
          "vs DR1 E130 attribute assumption $8/MMBtu")
        p("E134 check: WM collection $15.42B / (5,000/0.9 = 5,556 vehicles) =", round(15.42e9 / 5556 / 1e6, 2),
          "$M/vehicle-yr; Casella $1.84B / 2,000 trucks <=", round(1.84e9 / 2000 / 1e6, 2), "$M/truck-yr")
        p("Route-day cost build-up (FL-1 central, H): labour 25.39*1.40*10.5 =", round(25.39 * 1.40 * 10.5),
          "; truck 450k x CRF(7%,10y)=0.1424 x 1.1 spare / 260 =", round(450e3 * 0.1424 * 1.1 / 260),
          "; fuel 32 gal x 5.695 =", round(32 * 5.695), "; maint ~150 ->",
          round(25.39 * 1.40 * 10.5 + 450e3 * 0.1424 * 1.1 / 260 + 32 * 5.695 + 150), "$/route-day")
        # FL-6: share of airspace PV value coming from short-life sites (central inputs)
        b6 = {k: mid(s) for k, s in BASE["FL-6"].items()}
        sh = b6["s_short"] * DF(b6["T_short"], b6["r"], b6["g"])
        lg = (1 - b6["s_short"]) * DF(b6["T_long"], b6["r"], b6["g"])
        p(f"FL-6 central: short-life sites use {b6['s_short']:.0%} of airspace but carry {sh / (sh + lg):.0%} "
          f"of its PV scarcity value (T_short {b6['T_short']:.1f} y, T_long {b6['T_long']:.1f} y)")
        p("L14 annuity factor CRF(6%,30y) =", round(0.06 / (1 - 1.06 ** -30), 4))
        for a in ARCH:
            v = vcy_s[a]
            p(f"Vcy {a}: p10 {pct(v, .1):.2f} p50 {pct(v, .5):.2f} p90 {pct(v, .9):.2f} $/cy")
            if a != "FL-2":
                p(f"  L10 share of draws where internalization benefit < 0: {ben_neg[a] / NDRAW:.3f}")
    return rows


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    rows = run(out)
    for r_ in rows:
        print(f"{r_['lever']:5} {r_['arch']} p10={r_['p10']:>14,.0f} p50={r_['p50']:>14,.0f} "
              f"p90={r_['p90']:>14,.0f} c={r_['central']:>14,.0f} | {r_['dominant']}")
