#!/usr/bin/env bash
# Rebuilds the reference fixtures the Rust tests compare against.
# Needs the .NET SDK (CDC's VB code) and R with tidyverse.
# Run it under a real-memory limit, not ulimit -v (.NET reserves huge virtual
# memory and crashes under ulimit -v):
#   systemd-run --user --scope -p MemoryMax=3G oracle/regenerate.sh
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
python3 -I "$here/make_matched_inputs.py" > "$here/matched_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- matched < "$here/matched_inputs.csv" 2>/dev/null > "$fx/matched_oracle.csv"
Rscript "$here/r_matched.R" "$here/matched_inputs.csv" > "$fx/matched_r.csv"
python3 -I "$here/make_strata_inputs.py" > "$here/strata_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- strata < "$here/strata_inputs.csv" 2>/dev/null > "$fx/strata_oracle.csv"
Rscript "$here/r_strata.R" "$here/strata_inputs.csv" > "$fx/strata_r.csv"
python3 -I "$here/make_mxn_inputs.py" > "$here/mxn_inputs.csv"
dotnet run --project "$here/StatCalcOracle" -- mxn < "$here/mxn_inputs.csv" 2>/dev/null > "$fx/mxn_oracle.csv"
Rscript "$here/r_mxn.R" "$here/mxn_inputs.csv" > "$fx/mxn_r.csv"
dotnet run --project "$here/StatCalcOracle" -- freqci < "$here/freqci_inputs.csv" 2>/dev/null > "$fx/freqci_oracle.csv"
dotnet run --project "$here/StatCalcOracle" -- bd < "$here/strata_inputs.csv" 2>/dev/null | grep -v warning > "$fx/bd_oracle.csv"
Rscript "$here/r_bd.R" "$here/strata_inputs.csv" > "$fx/bd_r.csv"
echo "fixtures written to $fx"
