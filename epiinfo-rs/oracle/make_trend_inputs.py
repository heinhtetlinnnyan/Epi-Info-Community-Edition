"""Deterministic inputs for chi square for trend: rows 'score cases controls' joined by ';'."""
import random
rng = random.Random(20261129)
tables = [
    [(0, 10, 50), (1, 20, 45), (2, 30, 40), (3, 45, 30)],   # strong upward trend
    [(1, 17, 40), (2, 15, 22), (3, 22, 17)],
    [(0, 30, 30), (1, 30, 30), (2, 30, 30)],                 # no trend
    [(0, 5, 100), (1, 9, 90), (2, 15, 80), (3, 25, 60), (4, 40, 45)],
    [(10, 3, 20), (20, 6, 18), (35, 9, 15)],                 # unequal scores
]
for _ in range(300):
    k = rng.randint(2, 7)
    scores = sorted(rng.sample(range(0, 12), k)) if rng.random() < 0.3 else list(range(k))
    base = rng.uniform(0.05, 0.6); slope = rng.uniform(-0.1, 0.15)
    rows = []
    for s in scores:
        n = rng.randint(10, 400)
        p = min(0.95, max(0.02, base + slope * s))
        cases = max(1, sum(rng.random() < p for _ in range(n)))
        rows.append((s, cases, max(1, n - cases)))
    tables.append(rows)
for t in tables:
    print(";".join(f"{s} {a} {b}" for s, a, b in t))
