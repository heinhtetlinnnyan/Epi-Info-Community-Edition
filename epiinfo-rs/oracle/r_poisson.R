# Independent reference for the Poisson calculator (base R ppois / dpois).
#   Rscript oracle/r_poisson.R oracle/poisson_inputs.csv > crates/epi-stats/tests/fixtures/poisson_r.csv
args <- commandArgs(trailingOnly = TRUE)
d <- read.csv(args[1], header = FALSE, col.names = c("observed", "expected"))
x <- d$observed; l <- d$expected
out <- data.frame(observed = x, expected = l,
  lt = ifelse(x > 0, ppois(x - 1, l), 0), le = ppois(x, l), eq = dpois(x, l),
  ge = ifelse(x > 0, ppois(x - 1, l, lower.tail = FALSE), 1), gt = ppois(x, l, lower.tail = FALSE))
write.csv(format(out, digits = 17), stdout(), row.names = FALSE, quote = FALSE)
