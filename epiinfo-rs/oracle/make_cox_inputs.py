"""Deterministic Cox datasets: records 'time event stratum x1 x2 ..' joined
by ';'. Integer times give ties; a third use 2-3 strata."""
import math, random
rng = random.Random(20261203)
for i in range(120):
    k = rng.randint(1, 4)
    beta = [rng.uniform(-1, 1) for _ in range(k)]
    nstrata = 1 if i % 3 else rng.randint(2, 3)
    n = rng.choice([15, 40, 120, 300])
    recs = []
    for _ in range(n):
        x = [float(rng.random() < 0.5) if j % 2 == 0 else round(rng.gauss(0, 1), 3) for j in range(k)]
        s = rng.randrange(nstrata)
        rate = 0.05 * (1 + s) * math.exp(sum(b * v for b, v in zip(beta, x)))
        t = rng.expovariate(rate)
        c = rng.expovariate(0.03)
        tt = min(t, c)
        tt = max(1, round(tt)) if i % 2 else round(tt + 0.01, 2)
        recs.append([tt, 1 if t <= c else 0, s] + x)
    if sum(r[1] for r in recs) >= 3:
        print(";".join(" ".join(str(v) for v in r) for r in recs))
