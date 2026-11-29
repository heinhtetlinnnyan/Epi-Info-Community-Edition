"""Deterministic inputs for the Poisson calculator: observed,expected."""
import random
rng = random.Random(20261129)
rows = [(6, 1.16), (0, 1.16), (1, 0.5), (10, 10), (3, 12.5), (25, 9.3), (50, 30), (0, 0.01), (2, 0.001), (120, 100)]
for _ in range(300):
    lam = round(rng.choice([rng.uniform(0.01, 3), rng.uniform(1, 20), rng.uniform(10, 150)]), 3)
    x = max(0, int(rng.gauss(lam * rng.choice([0.3, 1, 1.5, 3]), 2 + lam ** 0.5)))
    rows.append((min(x, 160), lam))
for r in rows:
    print(f"{r[0]},{r[1]}")
