# Independent reference for stratified 2x2 tables:
#   mantelhaen.test (MH OR + Robins-Greenland-Breslow CI, MH chi-square with and
#   without continuity correction; exact = TRUE for the conditional MLE and exact CI)
#   and epiR::epi.2by2 for the Mantel-Haenszel risk ratio.
#   Rscript oracle/r_strata.R oracle/strata_inputs.csv > crates/epi-stats/tests/fixtures/strata_r.csv
suppressPackageStartupMessages(library(epiR))
args <- commandArgs(trailingOnly = TRUE)
cat("rows|mhOR|mhORlo|mhORhi|mhRR|mhRRlo|mhRRhi|cmle|exactLo|exactHi|chiUnc|pUnc|chiCor|pCor\n")
for (line in readLines(args[1])) {
  s <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  arr <- array(0, c(2, 2, nrow(s)))
  for (k in seq_len(nrow(s))) arr[, , k] <- matrix(s[k, ], 2, byrow = TRUE)
  u <- mantelhaen.test(arr, correct = FALSE); k2 <- mantelhaen.test(arr, correct = TRUE)
  e <- mantelhaen.test(arr, exact = TRUE)
  ep <- epi.2by2(arr, method = "cohort.count", conf.level = 0.95)$massoc.detail
  rr <- ep$RR.mh.wald
  v <- c(u$estimate, u$conf.int, rr$est, rr$lower, rr$upper, e$estimate, e$conf.int,
         u$statistic, u$p.value, k2$statistic, k2$p.value)
  cat(line, paste(sprintf("%.17g", unname(v)), collapse = "|"), sep = "|"); cat("\n")
}
