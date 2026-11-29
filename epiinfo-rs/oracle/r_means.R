# Independent reference for MEANS: descriptives (quantile type 2 = Epi Info's
# percentile rule) and group tests (aov F, bartlett.test, kruskal.test,
# t.test pooled and Welch).
#   Rscript oracle/r_means.R oracle/means_inputs.csv > crates/epi-stats/tests/fixtures/means_r.csv
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
cat("groups|desc|tests\n")
for (line in readLines(args[1])) {
  g <- lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric)
  desc <- sapply(g, function(x) {
    q <- quantile(x, c(.25, .5, .75), type = 2, names = FALSE)
    paste(f(c(length(x), sum(x), mean(x), var(x), sd(x), min(x), q, max(x))), collapse = ",")
  })
  tests <- "NA"
  if (length(g) >= 2) {
    y <- unlist(g); grp <- factor(rep(seq_along(g), lengths(g)))
    a <- summary(aov(y ~ grp))[[1]]
    b <- suppressWarnings(tryCatch(bartlett.test(g), error = function(e) list(statistic = NA, p.value = NA)))
    k <- kruskal.test(g)
    tests <- paste(f(c(a[1, "F value"], a[1, "Pr(>F)"], a[1, "Sum Sq"], a[2, "Sum Sq"],
                       unname(b$statistic), b$p.value, unname(k$statistic), k$p.value)), collapse = ",")
    if (length(g) == 2) {
      p <- t.test(g[[1]], g[[2]], var.equal = TRUE); w <- t.test(g[[1]], g[[2]])
      tests <- paste(tests, paste(f(c(p$statistic, p$parameter, p$p.value, p$conf.int,
                                      w$statistic, w$parameter, w$p.value, w$conf.int)), collapse = ","), sep = ",")
    }
  }
  cat(line, paste(desc, collapse = ";"), tests, sep = "|"); cat("\n")
}
