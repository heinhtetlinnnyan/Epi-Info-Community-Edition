# Epi Info Sieben is independent of CDC. Run from epiinfo-rs.
stopifnot(packageVersion("anthro") == "1.1.0")
v <- expand.grid(sex=c(1,2,NA), age=c(0,730,731,1826,1856),
                 weight=c(1,3.3464,14,40), lenhei=c(45,49.8842,65,83.24,110,120),
                 measure=c("L","H"), oedema=c("n","y"),stringsAsFactors=FALSE)
out <- do.call(anthro::anthro_zscores,v)
write.table(cbind(v,out[,c("zwei","fwei","zlen","flen","zwfl","fwfl")]),
            "crates/epi-stats/tests/anthstat/who2006.tsv",sep="\t",quote=FALSE,row.names=FALSE)
writeLines(c(R.version.string,paste("anthro",packageVersion("anthro")),
             "Inputs: sex 1 male 2 female; days, kg, cm; L recumbent H standing."),
           "crates/epi-stats/tests/anthstat/who2006-version.txt")
