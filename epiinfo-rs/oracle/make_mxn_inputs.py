"""Deterministic MxN tables: rows 'n n n' joined by ';'."""
import random
rng = random.Random(20261129)
tables = [
    [[10, 20, 30], [15, 15, 10]],
    [[5, 2, 1], [1, 4, 6], [2, 2, 3]],
    [[12, 5, 9, 7], [3, 11, 6, 8]],
    [[1, 0, 2], [0, 3, 1], [2, 1, 0]],
    [[20, 10], [15, 18], [5, 22]],
    [[30, 25, 10, 5], [20, 30, 25, 20], [5, 10, 20, 30]],
]
for _ in range(220):
    r = rng.randint(2, 5); c = rng.randint(2, 5)
    if r == 2 and c == 2:
        c = 3
    scale = rng.choice([3, 6, 12, 25]) if r * c > 12 else rng.choice([3, 8, 20, 40])
    t = [[rng.randint(0, scale) for _ in range(c)] for _ in range(r)]
    if all(sum(row) > 0 for row in t) and all(sum(t[i][j] for i in range(r)) > 0 for j in range(c)):
        tables.append(t)
for t in tables:
    print(";".join(" ".join(map(str, row)) for row in t))
