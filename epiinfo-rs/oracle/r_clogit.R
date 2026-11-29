# Independent reference for LOGISTIC with MATCHVAR: survival::clogit with the
# exact conditional likelihood.
#   Rscript oracle/r_clogit.R oracle/clogit_inputs.csv > crates/epi-stats/tests/fixtures/clogit_r.csv
suppressMessages(library(survival))
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- as.data.frame(m); names(d) <- c("y", "set", paste0("x", seq_len(ncol(m) - 2)))
  xs <- paste(names(d)[-(1:2)], collapse = " + ")
  fit <- clogit(as.formula(paste("y ~", xs, "+ strata(set)")), data = d, method = "exact",
                control = coxph.control(eps = 1e-14, toler.chol = 1e-15, iter.max = 100))
  s <- coef(summary(fit))[, c("coef", "se(coef)", "z", "Pr(>|z|)"), drop = FALSE]
  g <- c(fit$loglik[2], fit$loglik[1], 2 * diff(fit$loglik), fit$score, fit$n)
  cat(line, "|", paste(f(t(s)), collapse = ","), "|", paste(f(g), collapse = ","), "\n", sep = "")
}
