# Independent reference for the binomial calculator: pbinom/dbinom and the
# Clopper-Pearson interval from binom.test (as a proportion).
#   Rscript oracle/r_binomial.R oracle/binomial_inputs.csv > crates/epi-stats/tests/fixtures/binomial_r.csv
args <- commandArgs(trailingOnly = TRUE)
d <- read.csv(args[1], header = FALSE, col.names = c("n", "x", "pct"))
cat("n,x,pct,lt,le,eq,ge,gt,ci_lower,ci_upper\n")
for (i in seq_len(nrow(d))) {
  n <- d$n[i]; x <- d$x[i]; p <- d$pct[i] / 100
  ci <- binom.test(x, n, p)$conf.int
  v <- c(if (x > 0) pbinom(x - 1, n, p) else 0, pbinom(x, n, p), dbinom(x, n, p),
         if (x > 0) pbinom(x - 1, n, p, lower.tail = FALSE) else 1, pbinom(x, n, p, lower.tail = FALSE),
         ci[1], ci[2])
  cat(n, x, d$pct[i], sprintf("%.17g", v), sep = ","); cat("\n")
}
