# Independent reference for KMSURVIVAL: survival::survfit (Greenwood, log
# limits), survdiff (log-rank), and the Gehan-Breslow Wilcoxon written out.
#   Rscript oracle/r_km.R oracle/km_inputs.csv > crates/epi-stats/tests/fixtures/km_r.csv
suppressMessages(library(survival))
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
gehan <- function(time, status, group) {
  lv <- sort(unique(group)); G <- length(lv); u <- numeric(G - 1); V <- matrix(0, G - 1, G - 1)
  for (t in sort(unique(time[status == 1]))) {
    r <- sapply(lv, function(g) sum(time >= t & group == g)); d <- sapply(lv, function(g) sum(time == t & status == 1 & group == g))
    n <- sum(r); dt <- sum(d); w <- n
    u <- u + w * (d - r * dt / n)[1:(G - 1)]
    if (n > 1) V <- V + w^2 * dt * (n - dt) / (n^2 * (n - 1)) * (diag(n * r, G) - r %o% r)[1:(G - 1), 1:(G - 1), drop = FALSE]
  }
  drop(t(u) %*% solve(V, u))
}
for (line in readLines(args[1])) {
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- data.frame(time = m[, 1], status = m[, 2], group = m[, 3])
  parts <- c()
  for (g in sort(unique(d$group))) {
    s <- summary(survfit(Surv(time, status) ~ 1, data = d[d$group == g, ]), censored = TRUE)
    med <- summary(survfit(Surv(time, status) ~ 1, data = d[d$group == g, ]))$table["median"]
    tab <- cbind(s$time, s$n.risk, s$n.event, s$n.censor, s$surv, s$std.err, s$lower, s$upper)
    parts <- c(parts, paste(c(g, f(med), f(t(tab))), collapse = ","))
  }
  tests <- if (length(unique(d$group)) > 1) c(survdiff(Surv(time, status) ~ group, data = d)$chisq, gehan(d$time, d$status, d$group)) else c(NaN, NaN)
  cat(line, "|", paste(parts, collapse = "/"), "|", paste(f(tests), collapse = ","), "\n", sep = "")
}
