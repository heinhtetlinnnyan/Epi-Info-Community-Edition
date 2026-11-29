#!/usr/bin/env bash
# Rebuilds the reference fixtures the Rust tests compare against.
# Needs the .NET SDK (CDC's VB code) and R with tidyverse.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
fx="$here/../crates/epi-stats/tests/fixtures"
python3 -I "$here/make_inputs.py" > "$here/inputs.csv"
dotnet run --project "$here/StatCheck" -- --csv < "$here/inputs.csv" 2>/dev/null | grep -v warning > "$fx/sigtable_oracle.csv"
Rscript "$here/r_reference.R" "$here/inputs.csv" > "$fx/r_reference.csv"
python3 -I "$here/make_popsurvey_inputs.py" > "$here/popsurvey_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- popsurvey < "$here/popsurvey_inputs.csv" 2>/dev/null > "$fx/popsurvey_oracle.csv"
python3 -I "$here/make_cohort_inputs.py" > "$here/cohort_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- cohort < "$here/cohort_inputs.csv" 2>/dev/null > "$fx/cohort_oracle.csv"
python3 -I "$here/make_trend_inputs.py" > "$here/trend_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- trend < "$here/trend_inputs.csv" 2>/dev/null > "$fx/trend_oracle.csv"
Rscript "$here/r_trend.R" "$here/trend_inputs.csv" > "$fx/trend_r.csv"
python3 -I "$here/make_poisson_inputs.py" > "$here/poisson_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- poisson < "$here/poisson_inputs.csv" 2>/dev/null > "$fx/poisson_oracle.csv"
Rscript "$here/r_poisson.R" "$here/poisson_inputs.csv" > "$fx/poisson_r.csv"
python3 -I "$here/make_binomial_inputs.py" > "$here/binomial_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- binomial < "$here/binomial_inputs.csv" 2>/dev/null > "$fx/binomial_oracle.csv"
Rscript "$here/r_binomial.R" "$here/binomial_inputs.csv" > "$fx/binomial_r.csv"
echo "fixtures written to $fx"
