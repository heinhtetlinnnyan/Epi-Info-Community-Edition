# Independent reference for chi square for trend: R's prop.trend.test
# (Cochran-Armitage) times (n-1)/n gives Mantel's extension test.
#   Rscript oracle/r_trend.R oracle/trend_inputs.csv > crates/epi-stats/tests/fixtures/trend_r.csv
args <- commandArgs(trailingOnly = TRUE)
cat("rows|chi_mantel|p\n")
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  score <- m[, 1]; cases <- m[, 2]; total <- m[, 2] + m[, 3]; n <- sum(total)
  ca <- unname(prop.trend.test(cases, total, score)$statistic)
  chi <- ca * (n - 1) / n
  cat(sprintf("%s|%.17g|%.17g\n", line, chi, pchisq(chi, 1, lower.tail = FALSE)))
}
