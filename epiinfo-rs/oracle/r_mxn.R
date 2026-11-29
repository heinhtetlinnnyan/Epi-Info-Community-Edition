# Independent reference for MxN tables: Pearson chi-square (chisq.test) and
# Fisher's exact test (fisher.test, the same FEXACT network algorithm).
#   Rscript oracle/r_mxn.R oracle/mxn_inputs.csv > crates/epi-stats/tests/fixtures/mxn_r.csv
args <- commandArgs(trailingOnly = TRUE)
cat("rows|chi|df|p|fisherP\n")
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  ch <- suppressWarnings(chisq.test(m, correct = FALSE))
  # R's fisher.test can run for many minutes on larger tables and its time
  # limit cannot interrupt the compiled code, so Fisher is only computed up
  # to 120 people (NA above that; CDC still covers those where it agrees).
  f <- if (sum(m) <= 120) fisher.test(m, workspace = 2e8)$p.value else NA
  cat(line, sprintf("%.17g", c(unname(ch$statistic), unname(ch$parameter), ch$p.value, f)), sep = "|"); cat("\n")
}
