# Oracle for tests/matched.rs: R's clogit, mantelhaen.test, mcnemar.test.
library(survival)
p <- read.csv("match_pairs.csv"); p$case <- p$CASE == "Yes"; p$ex <- p$EXPOSED == "Yes"
print(mcnemar.test(table(p$ex[p$case], p$ex[!p$case]), correct = FALSE)$statistic)
f <- clogit(case ~ ex + strata(SETID), data = p, method = "exact"); s <- summary(f)
print(c(s$conf.int[1], s$conf.int[3], s$conf.int[4], s$coefficients[5]), digits = 12)
m <- read.csv("match_sets.csv"); m <- m[!is.na(m$EXPOSED), ]
key <- paste(m$SITE, m$SETNO)
t <- table(factor(m$EXPOSED, levels = 0:1), factor(m$CASE, levels = 0:1), key)
keep <- apply(t, 3, function(x) all(colSums(x) > 0))
mh <- mantelhaen.test(t[, , keep], correct = FALSE)
print(c(mh$estimate, mh$conf.int), digits = 12)
f <- clogit(CASE ~ EXPOSED + strata(key), data = m, method = "exact"); s <- summary(f)
print(c(s$conf.int[1], s$conf.int[3], s$conf.int[4], s$coefficients[5]), digits = 12)
