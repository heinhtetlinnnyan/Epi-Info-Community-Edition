"""Deterministic MEANS inputs: groups of values 'v v v;v v;...' (1-5 groups)."""
import random
rng = random.Random(20261129)
rows = [
    [[1, 2, 3, 4], [2, 4, 6, 8, 10]],
    [[5, 5, 5, 6], [5, 6, 6, 7], [8, 8, 9, 9, 9]],
    [[1, 2, 3, 4, 5, 6, 7, 8]],
    [[10, 20], [30, 40], [50, 60]],
]
for _ in range(296):
    k = rng.choice([1, 2, 2, 3, 4, 5])
    data = []
    for g in range(k):
        n = rng.choice([2, 3, 5, 8, 15, 40, 120])
        if rng.random() < 0.5:
            vals = [rng.randint(0, 12) + g for _ in range(n)]           # many ties
        else:
            vals = [round(rng.gauss(50 + 3 * g, rng.choice([2, 8, 20])), 2) for _ in range(n)]
        data.append(vals)
    rows.append(data)
for r in rows:
    print(";".join(" ".join(str(v) for v in g) for g in r))
