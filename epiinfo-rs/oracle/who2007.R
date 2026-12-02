# Independent of CDC. Run from epiinfo-rs.
stopifnot(packageVersion("anthroplus")=="1.1.0")
v <- expand.grid(sex=1:2,age_in_months=c(59.99,60,60.5,61,61.25,90,120,120.9,121,228,228.9,229),
                 height_in_cm=c(105,150),weight_in_kg=c(12,35,95),oedema=c("n","y"),stringsAsFactors=FALSE)
r <- do.call(anthroplus::anthroplus_zscores,v)
write.table(cbind(v,r[,c("zhfa","fhfa","zwfa","fwfa","zbfa","fbfa")]),
            "crates/epi-stats/tests/anthstat/who2007.tsv",quote=FALSE,row.names=FALSE,sep="\t")
writeLines(c(R.version.string,paste("anthroplus",packageVersion("anthroplus")),
             "Sex 1 male 2 female, months, cm, kg. Published tables begin at 61 months."),
           "crates/epi-stats/tests/anthstat/who2007-version.txt")
# Check the WHO 2006 fallback directly on the last published daily LMS rows.
rows <- list()
for (sex in c("boys","girls")) {
 f <- sprintf("crates/epi-stats/tables/who2006/wfa-%s-zscore-expanded-tables.xlsx",sex)
 d <- as.data.frame(readxl::read_xlsx(f))
 for (day in c(1827,1856)) {
  r <- d[d$Day==day,]
  rows[[length(rows)+1]] <- data.frame(sex,day,kg=r$M,z=0,pct=50)
 }
}
write.table(do.call(rbind,rows),"crates/epi-stats/tests/anthstat/who2006-last-month.tsv",sep="\t",row.names=FALSE,quote=FALSE)
