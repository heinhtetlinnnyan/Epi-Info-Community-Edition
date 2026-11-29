"""Deterministic discordant-pair counts X,Y for the matched-pair calculator."""
import random
rng = random.Random(20261129)
rows = [(30, 10), (10, 30), (5, 1), (1, 5), (12, 12), (3, 0), (0, 3), (8, 2), (100, 70), (40, 25), (1, 1), (2, 7)]
for _ in range(300):
    n = rng.choice([rng.randint(1, 15), rng.randint(15, 80), rng.randint(80, 400)])
    x = sum(rng.random() < rng.choice([0.3, 0.5, 0.65, 0.8]) for _ in range(n))
    rows.append((x, n - x))
for r in rows:
    print(f"{r[0]},{r[1]}")
