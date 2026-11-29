# Independent reference for COXPH: survival::coxph with Breslow ties (Epi
# Info's method), stratified when the set has more than one stratum.
#   Rscript oracle/r_cox.R oracle/cox_inputs.csv > crates/epi-stats/tests/fixtures/cox_r.csv
suppressMessages(library(survival))
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- as.data.frame(m); names(d) <- c("time", "status", "s", paste0("x", seq_len(ncol(m) - 3)))
  rhs <- paste(names(d)[-(1:3)], collapse = " + ")
  if (length(unique(d$s)) > 1) rhs <- paste(rhs, "+ strata(s)")
  fit <- coxph(as.formula(paste("Surv(time, status) ~", rhs)), data = d, ties = "breslow",
               control = coxph.control(eps = 1e-14, toler.chol = 1e-15, iter.max = 100))
  s <- coef(summary(fit))[, c("coef", "se(coef)", "z", "Pr(>|z|)"), drop = FALSE]
  g <- c(fit$loglik[2], fit$loglik[1], 2 * diff(fit$loglik), fit$score)
  cat(line, "|", paste(f(t(s)), collapse = ","), "|", paste(f(g), collapse = ","), "\n", sep = "")
}
