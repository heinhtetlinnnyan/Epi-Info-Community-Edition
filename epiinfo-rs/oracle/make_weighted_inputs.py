"""Deterministic weighted datasets: records 'w wi y01 ycont t ev x1 x2'
joined by ';' (w fractional, wi whole). For glm/coxph (w) and lm on
repeated records (wi)."""
import math, random
rng = random.Random(20261201)
for i in range(60):
    recs = []
    for _ in range(rng.choice([25, 60, 150])):
        x1 = float(rng.random() < 0.45); x2 = round(rng.gauss(0, 1.3), 3)
        p = 1 / (1 + math.exp(-(-0.6 + 0.9 * x1 - 0.5 * x2)))
        y01 = 1 if rng.random() < p else 0
        yc = round(10 + 3 * x1 + 2 * x2 + rng.gauss(0, 3), 2)
        rate = 0.08 * math.exp(0.7 * x1 + 0.3 * x2); t = rng.expovariate(rate); c = rng.expovariate(0.05)
        tt = max(1, round(min(t, c))); ev = 1 if t <= c else 0
        recs.append([round(rng.uniform(0.2, 4), 3), rng.randint(1, 4), y01, yc, tt, ev, x1, x2])
    print(";".join(" ".join(str(v) for v in r) for r in recs))
