# Independent reference for frequency weights: glm(binomial, weights=w),
# coxph(weights=w, ties="breslow"), and lm on records repeated wi times.
#   Rscript oracle/r_weighted.R oracle/weighted_inputs.csv > crates/epi-stats/tests/fixtures/weighted_r.csv
suppressMessages(library(survival))
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
for (line in readLines(args[1])) tryCatch({
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- as.data.frame(m); names(d) <- c("w", "wi", "y", "yc", "t", "ev", "x1", "x2")
  g <- suppressWarnings(glm(y ~ x1 + x2, binomial, d, weights = w, control = glm.control(epsilon = 1e-14, maxit = 100)))
  X <- model.matrix(g); p <- fitted(g)
  gse <- sqrt(diag(solve(crossprod(X, X * (d$w * p * (1 - p))))))
  cx <- coxph(Surv(t, ev) ~ x1 + x2, d, weights = w, ties = "breslow", control = coxph.control(eps = 1e-14, toler.chol = 1e-15, iter.max = 100))
  e <- d[rep(seq_len(nrow(d)), d$wi), ]
  l <- lm(yc ~ x1 + x2, e); ls <- coef(summary(l))
  out <- c(coef(g)[c(2, 3, 1)], gse[c(2, 3, 1)], coef(cx), sqrt(diag(if (is.null(cx$naive.var)) vcov(cx) else cx$naive.var)), cx$loglik[2],
           ls[c(2, 3, 1), 1], ls[c(2, 3, 1), 2], summary(l)$r.squared, cor(e$yc, e$x2), cor(e$yc, e$x2, method = "spearman"))
  cat(line, "|", paste(f(unname(out)), collapse = ","), "\n", sep = "")
}, error = function(e) NULL)
