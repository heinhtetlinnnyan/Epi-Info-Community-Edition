# Independent reference for the TABLES homogeneity tests (epiR::epi.2by2):
# bOR.homog (Breslow-Day), wOR.homog (Woolf, odds ratio), wRR.homog (Woolf,
# risk ratio).
#   Rscript oracle/r_bd.R oracle/strata_inputs.csv > crates/epi-stats/tests/fixtures/bd_r.csv
suppressPackageStartupMessages(library(epiR))
args <- commandArgs(trailingOnly = TRUE)
cat("rows|bOR|bORp|wOR|wORp|wRR|wRRp\n")
for (line in readLines(args[1])) {
  s <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  arr <- array(0, c(2, 2, nrow(s)))
  for (k in seq_len(nrow(s))) arr[, , k] <- matrix(s[k, ], 2, byrow = TRUE)
  x <- suppressWarnings(epi.2by2(arr, method = "cohort.count"))$massoc.detail
  v <- c(x$bOR.homog$test.statistic, x$bOR.homog$p.value, x$wOR.homog$test.statistic,
         x$wOR.homog$p.value, x$wRR.homog$test.statistic, x$wRR.homog$p.value)
  cat(line, paste(sprintf("%.17g", unname(v)), collapse = "|"), sep = "|"); cat("\n")
}
