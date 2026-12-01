#!/usr/bin/env python3
"""Side check for the L10 $/t cell: internalization benefit/t = tip - opex - cell/closure - V_cy/AUF,
same input ranges as fermi_levers.py FL-1 (independent stream, seed 7). Run: python3 -I l10_benefit_check.py"""
import math, random
r = random.Random(7)
def lu(a, b): return math.exp(r.uniform(math.log(a), math.log(b)))
v = []
for _ in range(20000):
    m = lu(14, 32.5); rr = r.uniform(.05, .08); g = r.uniform(0, .02); T = lu(8, 40); auf = r.uniform(.55, .80)
    vcy = m * ((1 + g) / (1 + rr)) ** T
    v.append(lu(45, 85) - lu(10, 20) - lu(9.5, 16) - vcy / auf)
v.sort(); p = lambda q: v[int(q * (len(v) - 1))]
print("FL-1 benefit $/t p10 %.1f p50 %.1f p90 %.1f; share<0 %.3f" % (p(.1), p(.5), p(.9), sum(x < 0 for x in v) / len(v)))
