"""Deterministic logistic-regression datasets: records 'y x1 x2 ..' joined by ';'."""
import math, random
rng = random.Random(20261129)
for _ in range(150):
    n = rng.choice([30, 60, 120, 250, 500])
    k = rng.randint(1, 4)
    beta = [rng.uniform(-1.5, 1.5) for _ in range(k)]
    b0 = rng.uniform(-1.5, 1)
    recs = []
    for _ in range(n):
        x = [float(rng.random() < 0.4) if j % 2 == 0 else round(rng.gauss(0, 1.5), 3) for j in range(k)]
        eta = b0 + sum(b * v for b, v in zip(beta, x))
        y = 1 if rng.random() < 1 / (1 + math.exp(-eta)) else 0
        recs.append([y] + x)
    if 0 < sum(r[0] for r in recs) < n:
        print(";".join(" ".join(str(v) for v in r) for r in recs))
