"""Deterministic inputs for the binomial calculator: total,numerator,expectedPercent."""
import random
rng = random.Random(20261129)
rows = [(16, 8, 23.5), (16, 0, 23.5), (10, 1, 50), (100, 30, 20), (50, 2, 1), (200, 120, 50), (30, 15, 50), (1000, 520, 50), (20, 19, 80)]
for _ in range(300):
    n = rng.choice([rng.randint(2, 30), rng.randint(30, 200), rng.randint(200, 1500)])
    p = round(rng.uniform(0.5, 99.5), 1)
    x = min(n - 1, max(0, int(rng.gauss(n * p / 100 * rng.choice([0.5, 1, 1.4]), 1 + (n * 0.25) ** 0.5))))
    rows.append((n, x, p))
for r in rows:
    print(f"{r[0]},{r[1]},{r[2]}")
