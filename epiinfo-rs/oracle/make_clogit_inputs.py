"""Deterministic matched datasets: records 'y set x1 x2 ..' joined by ';'.
Matching 1:1, 1:M and M:N (several cases per set); some sets carry no
information (all cases or all controls)."""
import math, random
rng = random.Random(20261201)
for i in range(120):
    k = rng.randint(1, 3)
    beta = [rng.uniform(-1.2, 1.2) for _ in range(k)]
    style = i % 3  # 0: 1:1, 1: 1:M, 2: M:N
    nsets = rng.choice([15, 40, 100])
    recs = []
    for s in range(nsets):
        size = 2 if style == 0 else rng.randint(2, 5) if style == 1 else rng.randint(3, 7)
        cases = 1 if style < 2 else rng.randint(1, size - 1)
        xs = [[float(rng.random() < 0.45) if j % 2 == 0 else round(rng.gauss(0, 1.2), 3) for j in range(k)] for _ in range(size)]
        # draw the cases with weights exp(x.beta) (without replacement)
        w = [math.exp(sum(b * v for b, v in zip(beta, x))) for x in xs]
        chosen = set()
        for _ in range(cases):
            idx = [j for j in range(size) if j not in chosen]
            tot = sum(w[j] for j in idx); u = rng.random() * tot
            for j in idx:
                u -= w[j]
                if u <= 0:
                    chosen.add(j); break
            else:
                chosen.add(idx[-1])
        if rng.random() < 0.05:
            chosen = set(range(size))  # uninformative
        for j, x in enumerate(xs):
            recs.append([1 if j in chosen else 0, s + 1] + x)
    print(";".join(" ".join(str(v) for v in r) for r in recs))
