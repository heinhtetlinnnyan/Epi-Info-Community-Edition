# Independent reference for matched pairs: mcnemar.test and the exact
# binomial test on the discordant pairs (binom.test, p = 0.5); the exact OR
# limits are the Clopper-Pearson limits on X/(X+Y) turned into odds.
#   Rscript oracle/r_matched.R oracle/matched_inputs.csv > crates/epi-stats/tests/fixtures/matched_r.csv
args <- commandArgs(trailingOnly = TRUE)
d <- read.csv(args[1], header = FALSE, col.names = c("X", "Y"))
cat("X,Y,mcnUnc,mcnUncP,mcnCor,mcnCorP,exact2P,exactLower,exactUpper\n")
for (i in seq_len(nrow(d))) {
  X <- d$X[i]; Y <- d$Y[i]
  m <- matrix(c(10, Y, X, 10), 2)
  u <- suppressWarnings(mcnemar.test(m, correct = FALSE)); k <- suppressWarnings(mcnemar.test(m, correct = TRUE))
  b <- binom.test(X, X + Y, 0.5); ci <- b$conf.int
  v <- c(u$statistic, u$p.value, k$statistic, k$p.value, b$p.value, ci[1] / (1 - ci[1]), ci[2] / (1 - ci[2]))
  cat(X, Y, sprintf("%.17g", unname(v)), sep = ","); cat("\n")
}
