"""Deterministic inputs for the cohort / two-group sample-size oracle.
Columns: alpha, power(%), ratio, p2, or, p1  (or = 0 -> p1 used directly)."""
import random
rng = random.Random(20261129)
rows = [(0.05, 80, 1, 0.05, 0, 0.10), (0.05, 80, 1, 0.05, 2.0, 0), (0.05, 90, 2, 0.20, 0, 0.35),
        (0.01, 80, 1, 0.40, 0, 0.25), (0.05, 80, 1, 0.05, 24.0, 0), (0.05, 80, 1, 0.40, 10.0, 0),
        (0.10, 70, 3, 0.15, 0, 0.30), (0.05, 40, 1, 0.30, 0, 0.45)]
for _ in range(500):
    alpha = rng.choice([0.2, 0.1, 0.05, 0.01, 0.001])
    power = rng.choice([50, 70, 80, 85, 90, 95, rng.randint(20, 99)])
    ratio = rng.choice([1, 1, 2, 3, 4, 0.5, round(rng.uniform(0.25, 5), 2)])
    p2 = round(rng.uniform(0.01, 0.9), 3)
    if rng.random() < 0.5:
        orr = round(rng.choice([rng.uniform(1.2, 10), rng.uniform(0.1, 0.8)]), 2)
        rows.append((alpha, power, ratio, p2, orr, 0))
    else:
        p1 = round(rng.uniform(0.01, 0.95), 3)
        if abs(p1 - p2) < 0.01:
            p1 = min(0.99, p2 + 0.05)
        rows.append((alpha, power, ratio, p2, 0, p1))
for r in rows:
    print(",".join(str(x) for x in r))
