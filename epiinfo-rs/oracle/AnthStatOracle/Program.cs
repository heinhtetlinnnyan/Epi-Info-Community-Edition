using System;
using System.Globalization;
using AnthStat;
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
Console.WriteLine("reference\tindicator\tx\tkey\tsex\tz\tpfromz");
foreach (short sex in new short[]{1,2})
foreach (var reference in new[]{"WHO 2006","WHO 2007","CDC 2000"})
foreach (var item in new[]{("BMI",0,16.0),("Head",1,45.0),("HtAge",2,95.0),("LgthAge",3,65.0),
                           ("WtAge",4,15.0),("WtHt",5,16.0),("WtLgth",6,14.0),("SSF",7,8.0),("TSF",8,9.0)}) {
    var (name,type,value)=item;
    if(reference=="WHO 2007" && type!=0 && type!=2 && type!=4) continue;
    if(reference=="CDC 2000" && type>6 || reference=="WHO 2006" && type==5) continue;
    foreach(double fraction in new[]{0.0,0.25,0.5,0.75}) {
        double key=(type==5 || type==6)?85:reference=="WHO 2007"?85:reference=="CDC 2000" && (type==0 || type==2 || type==4)?73:12;
        key+=fraction;
        double f=0;
        double z=reference switch {
            "WHO 2007"=>NutriDataCalc.GetZ_WHO2007(value,key,sex,(short)type,ref f),
            "WHO 2006"=>NutriDataCalc.GetZ_WHO2006(value,key,sex,(short)(type==3?2:type),ref f),
            _=>type switch {
                0=>NutriDataCalc.GetZ_CDC2000_BMI(value,key,sex,ref f),
                1=>NutriDataCalc.GetZ_CDC2000_Head(value,key,sex,ref f),
                2=>NutriDataCalc.GetZ_CDC2000_HtAge(value,key,sex,ref f),
                3=>NutriDataCalc.GetZ_CDC2000_LgthAge(value,key,sex,ref f),
                4=>NutriDataCalc.GetZ_CDC2000_WtAge(value,key,sex,ref f),
                5=>NutriDataCalc.GetZ_CDC2000_WtHt(key,value,sex,ref f),
                _=>NutriDataCalc.GetZ_CDC2000_WtLgth(key,value,sex,ref f)
            }
        };
        bool swap=reference=="CDC 2000" && (type==5 || type==6);
        Console.WriteLine($"{reference}\t{name}\t{(swap?key:value):R}\t{(swap?value:key):R}\t{sex}\t{z:R}\t{Math.Min(99.99,Math.Round(NutriDataCalc.GetPercentile(z),2)):R}");
    }
}
// Stored 73-month Nutrition visit; reference code re-evaluated on the original inputs.
double flag=0;
double bmi=47.9*703/(46.1*46.1);
double score=NutriDataCalc.GetZ_CDC2000_BMI(bmi,73,1,ref flag);
Console.WriteLine($"CDC 2000\tBMI\t{bmi:R}\t73\t1\t{score:R}\t{Math.Round(NutriDataCalc.GetPercentile(score),2):R}");
foreach (short sex in new short[]{1,2})
foreach (var (metric,type,min,max,value) in new[]{("HtAge",2,24,119,96.0),("LgthAge",3,0,23,65.0),
    ("WtAge",4,0,119,11.0),("WtHt",5,65,137,16.0),("WtLgth",6,49,100,10.0)}) {
    foreach (double key in new[]{(double)min,min+0.25,max-0.5,(double)max}) {
        double z=NutriDataCalc.GetZScoreNCHS(value,key,sex,(short)type,ref flag);
        Console.WriteLine($"NCHS 1977\t{metric}\t{value:R}\t{key:R}\t{sex}\t{z:R}\t{Math.Min(99.99,Math.Round(NutriDataCalc.GetPercentile(z),2)):R}");
    }
}
