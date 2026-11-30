"""Deterministic complex-sample datasets. Records 'stratum psu weight cat
exposed ill y dom' joined by ';'. 1-5 strata, 1-8 PSUs each (lonely PSUs
included), unequal weights, a 3-level category, 0/1 exposure and outcome,
a numeric y and a 0/1 domain."""
import math, random
rng = random.Random(20261130)
for i in range(120):
    recs = []
    for h in range(rng.randint(1, 5)):
        for a in range(1 if rng.random() < 0.15 else rng.randint(2, 8)):
            eff = rng.gauss(0, 0.6)  # cluster effect
            w = round(rng.uniform(1, 30), 2)
            for _ in range(rng.randint(3, 25)):
                x = 1 if rng.random() < 0.4 + 0.1 * eff else 0
                p = 1 / (1 + math.exp(-(-1 + 0.9 * x + eff)))
                ill = 1 if rng.random() < p else 0
                cat = rng.choices([0, 1, 2], weights=[1 + eff * 0.5 if eff > -1.5 else 0.2, 1, 1.5])[0]
                y = round(20 + 5 * x + 4 * eff + rng.gauss(0, 6), 2)
                dom = 1 if rng.random() < 0.55 else 0
                recs.append([h, a, round(w * rng.uniform(0.8, 1.2), 3), cat, x, ill, y, dom])
    # each dataset must have both exposures and both outcomes in both domains
    print(";".join(" ".join(str(v) for v in r) for r in recs))
