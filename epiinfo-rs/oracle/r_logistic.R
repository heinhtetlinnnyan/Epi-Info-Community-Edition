# Independent reference for LOGISTIC: glm(binomial) for the estimates. Terms
# listed predictors first, then the intercept (Epi Info's order).
# summary.glm takes SEs from the weights of the next-to-last IRLS step, which
# leaves ~1e-7 noise; so the information matrix and the score test are
# computed here directly, at glm's estimates and at the exact null fit.
#   Rscript oracle/r_logistic.R oracle/logistic_inputs.csv > crates/epi-stats/tests/fixtures/logistic_r.csv
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- as.data.frame(m); names(d) <- c("y", paste0("x", seq_len(ncol(m) - 1)))
  fit <- glm(y ~ ., family = binomial, data = d, control = glm.control(epsilon = 1e-14, maxit = 100))
  X <- model.matrix(fit); y <- d$y
  b <- coef(fit); p <- plogis(drop(X %*% b))
  se <- sqrt(diag(solve(crossprod(X, X * (p * (1 - p))))))
  z <- b / se
  s <- cbind(b, se, z, 2 * pnorm(-abs(z)))
  s <- s[c(2:nrow(s), 1), , drop = FALSE]
  p0 <- mean(y)
  ll0 <- sum(y * log(p0) + (1 - y) * log(1 - p0))
  g <- crossprod(X, y - p0)
  rao <- drop(t(g) %*% solve(crossprod(X) * p0 * (1 - p0), g))
  cat(line, "|", paste(f(t(s)), collapse = ","), "|",
      paste(f(c(logLik(fit), ll0, fit$null.deviance - fit$deviance, rao)), collapse = ","), "\n", sep = "")
}
