"""Writes the deterministic list of 2x2 tables the oracle is run on."""
import random, sys
rng = random.Random(20261129)
rows = [
    (46, 29, 17, 33, 0.95),   # Epi Info StatCalc default-style example
    (12, 5, 3, 9, 0.95), (1, 1, 1, 1, 0.95), (100, 50, 50, 100, 0.95),
    (0, 10, 5, 10, 0.95), (10, 0, 5, 10, 0.95), (10, 5, 0, 10, 0.95), (10, 5, 5, 0, 0.95),
    (0, 0, 5, 10, 0.95), (3, 0, 0, 3, 0.95), (1, 9, 9, 1, 0.95), (200, 3, 4, 150, 0.95),
]
for conf in (0.95, 0.99, 0.90):
    for _ in range(80):
        rows.append(tuple(rng.randint(1, 30) for _ in range(4)) + (conf,))
for _ in range(80):
    rows.append(tuple(rng.randint(0, 6) for _ in range(4)) + (0.95,))
for _ in range(60):
    rows.append(tuple(rng.randint(20, 400) for _ in range(4)) + (0.95,))
for r in rows:
    print(",".join(str(x) for x in r))
