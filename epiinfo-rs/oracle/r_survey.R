# Independent reference for CSFREQ / CSTABLES / CSMEANS: the survey package,
# Taylor linearization, PSUs within strata with replacement, lonely PSUs
# adding nothing ("certainty"). Estimates and SEs; Rust forms the limits.
#   Rscript oracle/r_survey.R oracle/survey_inputs.csv > crates/epi-stats/tests/fixtures/survey_r.csv
suppressMessages(library(survey))
options(survey.lonely.psu = "certainty")
args <- commandArgs(trailingOnly = TRUE)
f <- function(x) sprintf("%.17g", x)
for (line in readLines(args[1])) tryCatch({
  m <- do.call(rbind, lapply(strsplit(strsplit(line, ";")[[1]], " "), as.numeric))
  d <- as.data.frame(m); names(d) <- c("h", "a", "w", "cat", "x", "ill", "y", "dom")
  d$cat <- factor(d$cat, levels = 0:2)
  des <- svydesign(ids = ~a, strata = ~h, weights = ~w, data = d, nest = TRUE)
  out <- c(degf(des))
  # CSFREQ: percent of each category, whole sample and in dom == 1
  fr <- svymean(~cat, des); out <- c(out, coef(fr), SE(fr))
  fr1 <- svymean(~cat, subset(des, dom == 1)); out <- c(out, coef(fr1), SE(fr1))
  # CSMEANS: mean of y overall, in dom == 1, and dom 1 minus dom 0
  mn <- svymean(~y, des); out <- c(out, coef(mn), SE(mn))
  b <- svyby(~y, ~dom, des, svymean, covmat = TRUE)
  dif <- svycontrast(b, c(-1, 1)); out <- c(out, coef(b)[2], SE(b)[2], coef(dif), SE(dif))
  # CSTABLES 2 x 2: ill by x
  bx <- svyby(~ill, ~x, des, svymean, covmat = TRUE)  # rows x = 0, 1
  lrr <- svycontrast(bx, quote(log(`1` / `0`)))
  lor <- svycontrast(bx, quote(log(`1` / (1 - `1`)) - log(`0` / (1 - `0`))))
  rd <- svycontrast(bx, quote(`1` - `0`))
  out <- c(out, exp(coef(lrr)), SE(lrr), exp(coef(lor)), SE(lor), coef(rd), SE(rd))
  cat(line, "|", paste(f(unname(out)), collapse = ","), "\n", sep = "")
}, error = function(e) NULL)  # sets without both exposures, outcomes or domains are skipped
