# Independent of CDC. Run from epiinfo-rs with anthro 1.1.0.
# Compare WHO's rounded output with a separate calculation on its LMS rows.
stopifnot(packageVersion("anthro") == "1.1.0")
options(digits=17)
cases <- expand.grid(sex=1:2,age=c(0,90,91,730,731,1826),
                     lenhei=c(44.99,65,83.24,110.01,120),
                     measure=c("L","H",NA_character_),oedema=c("n","y"),
                     stringsAsFactors=FALSE)
cases$weight <- rep(c(2,9,15,45),length.out=nrow(cases))
cases$headc <- rep(c(35,45,60),length.out=nrow(cases))
cases$armc <- rep(c(9,15,25),length.out=nrow(cases))
cases$triskin <- rep(c(2,8,18),length.out=nrow(cases))
cases$subskin <- rep(c(2,8,18),length.out=nrow(cases))
path <- "crates/epi-stats/tests/anthstat/who2006-lms.tsv"
out <- do.call(anthro::anthro_zscores,cases)
standards <- c(wei="wei",len="len",wfl="wfl",bmi="bmi",hc="hc",ac="ac",ts="ts",ss="ss")
measurements <- list(wei=cases$weight,len=out$clenhei,wfl=cases$weight,bmi=out$cbmi,
                     hc=cases$headc,ac=cases$armc,ts=cases$triskin,ss=cases$subskin)
result <- list()
for (ind in names(standards)) {
  for (i in seq_len(nrow(cases))) {
    z <- out[[paste0("z",ind)]][i]
    flag <- out[[paste0("f",ind)]][i]
    raw <- NA_real_
    if (!is.na(z)) {
      series <- if (ind=="wfl" && cases$age[i]>=731) "wfh" else standards[[ind]]
      tbl <- get(paste0("growthstandards_",series,"anthro"),asNamespace("anthro"))
      tbl <- tbl[tbl$sex==cases$sex[i],]
      key <- if (ind=="wfl") out$clenhei[i] else cases$age[i]
      lookup <- function(col) approx(tbl[[2]],tbl[[col]],key)$y
      l <- lookup("l"); m <- lookup("m"); s <- lookup("s")
      x <- measurements[[ind]][i]
      raw <- if(l==0) log(x/m)/s else ((x/m)^l-1)/(l*s)
      at <- function(k) if(l==0) m*exp(s*k) else m*(1+l*s*k)^(1/l)
      if (!(ind %in% c("hc","len")) && abs(raw)>3) {
        side <- sign(raw)
        raw <- 3*side + (x-at(3*side))/abs(at(3*side)-at(2*side))
      }
    }
    result[[length(result)+1]] <- cbind(cases[i,],ind,z,flag,raw,pct=100*pnorm(raw))
  }
}
write.table(do.call(rbind,result),path,sep="\t",row.names=FALSE,quote=FALSE)
young <- anthro::anthro_zscores(sex=1,age=180,weight=7,lenhei=65,measure="H")
write.table(data.frame(sex=1,day=180,kg=7,cm=65,position="H",young[,c("clenhei","c9mo_flag","zlen","zwfl","zbmi")]),
            "crates/epi-stats/tests/anthstat/young-standing.tsv",sep="\t",row.names=FALSE,quote=FALSE)
