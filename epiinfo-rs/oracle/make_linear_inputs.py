"""Deterministic linear-regression datasets: records 'y x1 x2 ..' joined by ';'.
A third have one predictor (correlations); integer x and rounded y give ties."""
import random
rng = random.Random(20261130)
for i in range(150):
    n = rng.choice([8, 20, 50, 150, 400])
    k = 1 if i % 3 == 0 else rng.randint(2, 5)
    beta = [rng.uniform(-3, 3) for _ in range(k)]
    b0 = rng.uniform(-10, 50)
    sd = rng.choice([0.5, 2, 10])
    recs = []
    for _ in range(n):
        x = [float(rng.randint(0, 6)) if j % 2 == 0 else round(rng.gauss(30, 8), 2) for j in range(k)]
        y = round(b0 + sum(b * v for b, v in zip(beta, x)) + rng.gauss(0, sd), 1 if i % 2 else 3)
        recs.append([y] + x)
    print(";".join(" ".join(str(v) for v in r) for r in recs))
