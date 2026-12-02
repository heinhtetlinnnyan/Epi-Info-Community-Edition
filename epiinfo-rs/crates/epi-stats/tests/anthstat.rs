use epi_stats::anthstat::*;

#[test]
fn who2006_oracle() {
    let mut max=0f64;
    let mut counts=[0;2];
    for line in include_str!("anthstat/who2006.tsv").lines().skip(1) {
        let c:Vec<_>=line.split('\t').collect();
        let v=Visit {sex:match c[0] {"1"=>Some(Sex::Boy),"2"=>Some(Sex::Girl),_=>None},age_days:c[1].parse().ok(),kg:c[2].parse().ok(),cm:c[3].parse().ok(),position:Some(if c[4]=="L" {Position::Recumbent}else{Position::Standing}),oedema:c[5]=="y"};
        for (i,indicator) in [Indicator::WeightForAge,Indicator::HeightForAge,Indicator::WeightForSize].into_iter().enumerate() {
            let actual=who2006(v,indicator);
            let expected=c[6+i*2];
            if expected=="NA" {
                assert!(actual.is_err() && !matches!(actual,Err(Missing::Table)),"{line}: {actual:?}");
                counts[1]+=1;
            }else{
                let s=actual.unwrap();
                let d=(s.z-expected.parse::<f64>().unwrap()).abs();
                max=max.max(d);
                assert!(d<=0.0050000001,"{line}: {s:?}");
                assert_eq!(s.flagged,c[7+i*2]=="1","{line}");
                counts[0]+=1;
            }
        }
    }
    println!("{counts:?} scored/missing; max difference {max}");
}
