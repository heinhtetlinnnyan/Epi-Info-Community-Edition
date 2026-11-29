"""Deterministic stratified 2x2 tables: 'a b c d' per stratum joined by ';'."""
import random
rng = random.Random(20261129)
tables = [
    [(10, 20, 5, 40), (15, 10, 10, 30)],
    [(46, 29, 17, 33), (30, 25, 12, 40), (8, 12, 3, 20)],
    [(5, 5, 5, 5), (6, 4, 4, 6)],
    [(2, 8, 1, 9), (3, 7, 2, 8), (1, 9, 1, 9), (4, 6, 2, 8)],
    [(20, 80, 10, 90), (15, 35, 20, 30)],          # opposing effects
]
for _ in range(250):
    k = rng.randint(2, 5)
    scale = rng.choice([8, 20, 60, 150])
    orr = rng.choice([0.4, 1, 1.5, 2.5, 4])
    t = []
    for _ in range(k):
        n1 = rng.randint(3, scale); n0 = rng.randint(3, scale)
        p0 = rng.uniform(0.05, 0.6); p1 = min(0.95, p0 * orr / (1 - p0 + p0 * orr))
        a = sum(rng.random() < p1 for _ in range(n1)); c = sum(rng.random() < p0 for _ in range(n0))
        t.append((a, n1 - a, c, n0 - c))
    # keep tables where every stratum has both rows and both columns
    if all(a + b > 0 and c + d > 0 and a + c > 0 and b + d > 0 for a, b, c, d in t) and sum(b * c for a, b, c, d in t) > 0 and sum(a * d for a, b, c, d in t) > 0:
        tables.append(t)
for t in tables:
    print(";".join(" ".join(map(str, s)) for s in t))
