# Independent reference from R for the 2x2 port (base R + epiR).
#   Rscript oracle/r_reference.R oracle/inputs.csv > crates/epi-stats/tests/fixtures/r_reference.csv
suppressPackageStartupMessages(library(tidyverse))
args <- commandArgs(trailingOnly = TRUE)
inp <- read_csv(args[1], col_names = c("a", "b", "c", "d", "conf"), show_col_types = FALSE)

one <- function(a, b, c, d, conf) {
  m <- matrix(c(a, c, b, d), 2)              # rows: exposed+/-, cols: outcome+/-
  informative <- !(a * d == 0 && b * c == 0)
  f <- if (informative) fisher.test(m, conf.level = conf) else NULL
  chi <- function(correct) suppressWarnings(tryCatch(
    unname(chisq.test(m, correct = correct)[c("statistic", "p.value")]),
    error = function(e) list(NA_real_, NA_real_)))
  u <- chi(FALSE); y <- chi(TRUE)
  tibble(a, b, c, d, conf,
         cmle = if (is.null(f)) NA_real_ else unname(f$estimate),
         fisher_lower = if (is.null(f)) NA_real_ else f$conf.int[1],
         fisher_upper = if (is.null(f)) NA_real_ else f$conf.int[2],
         fisher_p2 = if (is.null(f)) NA_real_ else f$p.value,
         chi_uncorrected = u[[1]], chi_uncorrected_p = u[[2]],
         chi_yates = y[[1]], chi_yates_p = y[[2]])
}
out <- pmap_dfr(inp, one)
write_csv(out, stdout(), na = "")
