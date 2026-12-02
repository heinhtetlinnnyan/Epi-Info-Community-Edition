# Independent of CDC. Run from epiinfo-rs. Expected values come from CDC/NCHS CSVs.
options(digits=17)
folder <- "crates/epi-stats/tables/cdc2000"
fixtures <- "crates/epi-stats/tests/anthstat"
all <- list()
for (file in Sys.glob(file.path(folder,"*.csv"))) {
  d <- read.csv(file, colClasses="character",fileEncoding="UTF-8-BOM")
  d <- d[d$Sex %in% c("1","2"),]
  d[] <- lapply(d,as.numeric)
  for (p in c(3,50,97)) {
    all[[length(all)+1]] <- data.frame(series=tools::file_path_sans_ext(basename(file)),sex=d$Sex,
        key=d[[2]],x=d[[paste0("P",p)]],z=qnorm(p/100),pct=p)
  }
}
write.table(do.call(rbind,all),file.path(fixtures,"cdc2000.tsv"),sep="\t",row.names=FALSE,quote=FALSE)
writeLines(c(R.version.string,"CDC 2000 published P3/P50/P97; months or cm, kg or cm or BMI (kg/m2).",
             "https://www.cdc.gov/growthcharts/cdc-data-files.htm","Original table versions pinned in tables/cdc2000/SHA256SUMS."),
           file.path(fixtures,"cdc2000-version.txt"))
# Modified-z cut points from CDC SAS table 2. Sample each side.
limits <- list(wtageinf=c(-5,8),statage=c(-5,4),bmiagerev=c(-4,8),hcageinf=c(-5,5),wtstat=c(-4,8))
rows <- list()
for (series in names(limits)) {
  d <- read.csv(file.path(folder,paste0(series,".csv")))[10,]
  d[] <- lapply(d,as.numeric)
  for (cut in limits[[series]]) for (delta in c(-0.01,0.01)) {
    value <- cut+delta
    step <- abs(d$M*(1+d$L*d$S*2*sign(value))^(1/d$L)-d$M)/2
    rows[[length(rows)+1]] <- data.frame(series,sex=d$Sex,key=d[[2]],x=d$M+value*step,
        flagged=as.integer(value<limits[[series]][1] || value>limits[[series]][2]))
  }
}
write.table(do.call(rbind,rows),file.path(fixtures,"cdc-flags.tsv"),sep="\t",row.names=FALSE,quote=FALSE)
# Nutrition supplies length then weight for CDC. Use published LMS at that length.
w <- read.csv(file.path(folder,"wtleninf.csv"))
rows <- list()
for(sex in 1:2) for(cm in c(85,85.25,85.5,85.75)) {
 d <- w[w$Sex==sex,]
 lookup <- function(col) approx(d$Length,d[[col]],cm)$y
 l <- lookup("L"); m <- lookup("M"); s <- lookup("S")
 z <- ((14/m)^l-1)/(l*s)
 rows[[length(rows)+1]] <- data.frame(sex,cm,kg=14,z,pct=round(100*pnorm(z),2))
}
write.table(do.call(rbind,rows),file.path(fixtures,"cdc-wtlgth.tsv"),sep="\t",row.names=FALSE,quote=FALSE)
