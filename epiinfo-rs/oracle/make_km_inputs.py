"""Deterministic survival datasets: records 'time event group' joined by ';'.
1-4 groups, integer times with ties (failures and censorings together)."""
import random
rng = random.Random(20261202)
for i in range(120):
    groups = 1 + i % 4
    n = rng.choice([6, 20, 60, 200])
    recs = []
    for _ in range(n):
        g = rng.randrange(groups)
        t = max(1, round(rng.expovariate(1 / (10 + 6 * g)))) if i % 2 else round(rng.expovariate(1 / (10 + 6 * g)) + 0.05, 1)
        recs.append([t, 1 if rng.random() < 0.7 else 0, g])
    print(";".join(" ".join(str(v) for v in r) for r in recs))
