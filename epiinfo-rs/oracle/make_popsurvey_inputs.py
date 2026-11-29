"""Deterministic inputs for the population-survey oracle."""
import random
rng = random.Random(20261129)
rows = [(999999, 50, 5, 1.0, 1), (10000, 50, 5, 1.0, 1), (5000, 20, 3, 2.0, 30),
        (999999, 50, 5, 2.0, 30), (100, 50, 5, 1.0, 1), (1000000, 10, 1, 1.5, 10),
        (999999, 1, 0.5, 1.0, 1), (500, 99, 1, 1.0, 1)]
for _ in range(500):
    rows.append((rng.choice([50, 200, 1000, 5000, 20000, 100000, 999999, rng.randint(30, 2_000_000)]),
                 rng.choice([round(rng.uniform(1, 99), 1), rng.randint(1, 99)]),
                 rng.choice([1, 2, 3, 5, 7, 10, round(rng.uniform(0.5, 15), 1)]),
                 rng.choice([1.0, 1.5, 2.0, round(rng.uniform(1, 4), 2)]),
                 rng.choice([1, 1, 10, 20, 30, rng.randint(1, 60)])))
for r in rows:
    print(",".join(str(x) for x in r))
