// Reference oracle for StatCalc's sample-size calculators.
// The functions in class Cdc are copied verbatim from CDC's WPF controls
// (which cannot be built on Linux):
//   CalculateSampleSizes, ANorm, Norm  <- EpiDashboard/StatCalc/PopulationSurvey.xaml.cs
//   Calculate (cohort)                 <- EpiDashboard/StatCalc/Cohort.xaml.cs
//   GetChiSquareForTrend, calcP        <- EpiDashboard/StatCalc/ChiSquareControl.xaml.cs
// Poisson and binomial call CDC's own Strat2x2.poipdf / binpdf (Strat2X2.vb) directly;
// matched calls Epi.Statistics.pmccTable.statTable directly.
// Only the lines that wrote to text boxes were changed to return the values.
//
//   dotnet run -- popsurvey < "pop,freq,margin,de,clusters"
//   dotnet run -- cohort    < "alpha,power,ratio,pUnexposed,oddsRatio,pExposed"
//       (proportions as fractions; oddsRatio 0 means "use pExposed")
//   dotnet run -- trend     < "score cases controls;score cases controls;..."
//   dotnet run -- poisson   < "observed,expected"
//   dotnet run -- binomial  < "total,numerator,expectedPercent"
//   dotnet run -- matched   < "X,Y"  (X = case exposed & control not, Y = the reverse)
//   dotnet run -- mxn       < "row;row;..." each row "n n n" (SingleMxN.CalcChiSq / CalcFisher,
//       non-classic layout as the Dashboard crosstab; df and p as Analysis TABLES)
//   dotnet run -- freqci    < "count,total"  (cFreq.ExactCI and cFreq.WILSON from freq.vb,
//       the limits Analysis FREQ prints; it uses exact below n = 300, Wilson from 300)
//   dotnet run -- bd        < "a b c d;a b c d;..."  (Analysis TABLES homogeneity tests:
//       Single2x2.bdtOR around the MH odds ratio, bdOR, bdRR; df = strata - 1)
//   dotnet run -- strata    < "a b c d;a b c d;..."  (summary of StatCalc's 2 x 2 x N,
//       same calls and zero-cell branches as EpiDashboard/StatCalc/TwoByTwo.xaml.cs)
using System.Globalization;
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;

string mode = args.Length > 0 ? args[0] : "popsurvey";
var header = mode switch
{
    "popsurvey" => "pop,freq,margin,de,clusters,n80,n90,n95,n97,n99,n999,n9999",
    "cohort" => "alpha,power,ratio,p2,or,p1,kelsey1,kelsey2,kelseyTotal,fleiss1,fleiss2,fleissTotal,fleissCC1,fleissCC2,fleissCCTotal",
    "trend" => "rows|chi|p|oddsRatios",
    "poisson" => "observed,expected,lt,le,eq,ge,gt",
    "binomial" => "n,x,pct,lt,le,eq,ge,gt,p2,lcl,ucl",
    "mxn" => "rows|chi|flag|df|p|fisherP",
    "freqci" => "count,total,exactLower,exactUpper,wilsonLower,wilsonUpper",
    "bd" => "rows|bdtOR|bdtORp|bdOR|bdORp|bdRR|bdRRp",
    "strata" => "rows|mhOR|mhORlo|mhORhi|mhRR|mhRRlo|mhRRhi|cmle|exactLo|exactHi|chiUnc|pUnc|chiCor|pCor",
    "matched" => "X,Y,or,orLower,orUpper,fisherLower,fisherUpper,mcnUnc,mcnUncP,mcnCor,mcnCorP,fisherP,fisher2P",
    _ => throw new ArgumentException("mode must be popsurvey, cohort, trend, poisson, binomial, matched, strata, mxn, freqci or bd"),
};
Console.WriteLine(header);
string line;
int hung = 0;
while ((line = Console.ReadLine()) != null)
{
    line = line.Trim();
    if (line.Length == 0 || line.StartsWith("#")) continue;
    if (mode == "freqci")
    {
        var pc = line.Split(',');
        double a = double.Parse(pc[0], CultureInfo.InvariantCulture), m = double.Parse(pc[1], CultureInfo.InvariantCulture);
        var f = new StatisticsRepository.cFreq();
        double el = double.NaN, eu = double.NaN, wl = 0, wu = 0;
        // FREQ only calls ExactCI below n = 300 (Wilson above); ExactCI also
        // loops forever for large n (e.g. 1 of 1000). Below 300, give it 2 s
        // on a background thread and record NaN if it does not return.
        if (m >= 300) { f.WILSON(a, m, 1.96, ref wl, ref wu); Console.WriteLine($"{line},NaN,NaN,{wl.ToString("R", CultureInfo.InvariantCulture)},{wu.ToString("R", CultureInfo.InvariantCulture)}"); continue; }
        var t = new System.Threading.Thread(() => { double l = 0, u = 0; f.ExactCI(a, m, 95.0, ref l, ref u); el = l; eu = u; }) { IsBackground = true };
        t.Start();
        bool done = t.Join(2000);
        if (!done) { el = double.NaN; eu = double.NaN; hung++; }
        f.WILSON(a, m, 1.96, ref wl, ref wu);
        Console.WriteLine($"{line},{string.Join(",", new[] { el, eu, wl, wu }.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        Console.Out.Flush();
        if (hung >= 20) { Console.Error.WriteLine("too many hung ExactCI calls; stopping"); break; }
        continue;
    }
    if (mode == "mxn")
    {
        var t = line.Split(';').Select(r => r.Trim().Split(' ').Select(v => int.Parse(v)).ToArray()).ToArray();
        var dt = new System.Data.DataTable();
        dt.Columns.Add("Label");
        for (int j = 0; j < t[0].Length; j++) dt.Columns.Add("C" + j, typeof(double));
        for (int i = 0; i < t.Length; i++)
        {
            var dr = dt.NewRow(); dr[0] = "R" + i;
            for (int j = 0; j < t[i].Length; j++) dr[j + 1] = (double)t[i][j];
            dt.Rows.Add(dr);
        }
        var rowsArr = dt.Select();
        double[] chi = Epi.Statistics.SingleMxN.CalcChiSq(rowsArr, false);
        double df = (t.Length - 1) * (t[0].Length - 1);
        double pchi = Epi.Statistics.SharedResources.PValFromChiSq(chi[0], df);
        double fp = double.NaN;
        try { fp = Epi.Statistics.SingleMxN.CalcFisher(rowsArr, false); } catch { }
        Console.WriteLine($"{line}|{string.Join("|", new[] { chi[0], chi[1], df, pchi, fp }.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    if (mode == "bd")
    {
        var t = line.Split(';').Select(r => r.Trim().Split(' ').Select(v => double.Parse(v, CultureInfo.InvariantCulture)).ToArray()).ToArray();
        var yy = t.Select(r => r[0]).ToList(); var yn = t.Select(r => r[1]).ToList(); var ny = t.Select(r => r[2]).ToList(); var nn = t.Select(r => r[3]).ToList();
        var s2 = new StatisticsRepository.Strat2x2();
        double mh = (double)s2.ComputeOddsRatio(yy.ToArray(), yn.ToArray(), ny.ToArray(), nn.ToArray());
        double df = yy.Count - 1.0;
        double bdt = Epi.Statistics.Single2x2.bdtOR(yy, yn, ny, nn, mh);
        double bdo = Epi.Statistics.Single2x2.bdOR(yy, yn, ny, nn);
        double bdr = Epi.Statistics.Single2x2.bdRR(yy, yn, ny, nn);
        var vals = new double[] { bdt, (double)s2.pForChisq(bdt, df), bdo, (double)s2.pForChisq(bdo, df), bdr, (double)s2.pForChisq(bdr, df) };
        Console.WriteLine($"{line}|{string.Join("|", vals.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    if (mode == "strata")
    {
        var t = line.Split(';').Select(r => r.Trim().Split(' ').Select(v => double.Parse(v, CultureInfo.InvariantCulture)).ToArray()).ToArray();
        double[] yy = t.Select(r => r[0]).ToArray(), yn = t.Select(r => r[1]).ToArray(), ny = t.Select(r => r[2]).ToArray(), nn = t.Select(r => r[3]).ToArray();
        var s2 = new StatisticsRepository.Strat2x2();
        double or = (double)s2.ComputeOddsRatio(yy, yn, ny, nn);
        double zor = (double)s2.ZSElnOR(yy, yn, ny, nn);
        double rr = (double)s2.ComputedRR(yy, yn, ny, nn);
        double zrr = (double)s2.ZSElnRR(yy, yn, ny, nn);
        double mleOR, lo, hi;
        if (yn.Sum() == 0.0 || ny.Sum() == 0.0) { mleOR = double.PositiveInfinity; lo = (double)s2.exactorln(yy, yn, ny, nn); hi = double.PositiveInfinity; }
        else if (yy.Sum() == 0.0 || nn.Sum() == 0.0) { mleOR = 0.0; lo = 0.0; hi = (double)s2.exactorun(yy, yn, ny, nn, ref mleOR); }
        else { mleOR = (double)s2.ucestimaten(yy, yn, ny, nn); lo = (double)s2.exactorln(yy, yn, ny, nn); hi = (double)s2.exactorun(yy, yn, ny, nn, ref mleOR); }
        double cu = s2.ComputeUnChisq(yy, yn, ny, nn), cc = s2.ComputeCorrChisq(yy, yn, ny, nn);
        var vals = new double[] { or, or * Math.Exp(-zor), or * Math.Exp(zor), rr, rr * Math.Exp(-zrr), rr * Math.Exp(zrr), mleOR, lo, hi,
            cu, (double)s2.pForChisq(cu), cc, (double)s2.pForChisq(cc) };
        Console.WriteLine($"{line}|{string.Join("|", vals.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    if (mode == "trend")
    {
        var rows = line.Split(';').Select(r => r.Trim().Split(' ').Select(v => double.Parse(v, CultureInfo.InvariantCulture)).ToArray()).ToArray();
        var t = Cdc.GetChiSquareForTrend(rows.Select(r => r[0]).ToArray(), rows.Select(r => r[1]).ToArray(), rows.Select(r => r[2]).ToArray());
        Console.WriteLine($"{line}|{t.chi.ToString("R", CultureInfo.InvariantCulture)}|{t.p.ToString("R", CultureInfo.InvariantCulture)}|{string.Join(" ", t.ors.Select(o => o.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    var p = line.Split(',');
    if (mode == "poisson")
    {
        double lt = 0, le = 0, eq = 0, ge = 0, gt = 0;
        new StatisticsRepository.Strat2x2().poipdf(int.Parse(p[0]), double.Parse(p[1], CultureInfo.InvariantCulture), ref lt, ref le, ref eq, ref ge, ref gt);
        Console.WriteLine($"{line},{string.Join(",", new[] { lt, le, eq, ge, gt }.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    if (mode == "matched")
    {
        var m = new Epi.Statistics.pmccTable().statTable(double.Parse(p[0], CultureInfo.InvariantCulture), double.Parse(p[1], CultureInfo.InvariantCulture));
        var vals = new double[] { m.OddsRatioEstimate ?? double.NaN, m.OddsRatioLower ?? double.NaN, m.OddsRatioUpper ?? double.NaN,
            m.OddsRatioFisherLower, m.OddsRatioFisherUpper, m.McNemarUncorrectedVal, m.McNemarUncorrected2P,
            m.McNemarCorVal, m.McNemarCor2P, m.FisherExactP, m.FisherExact2P };
        Console.WriteLine($"{line},{string.Join(",", vals.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))}");
        continue;
    }
    if (mode == "binomial")
    {
        double lt = 0, le = 0, eq = 0, ge = 0, gt = 0, p2 = 0; int lcl = 0, ucl = 0;
        new StatisticsRepository.Strat2x2().binpdf(int.Parse(p[0]), int.Parse(p[1]), double.Parse(p[2], CultureInfo.InvariantCulture) / 100.0, ref lt, ref le, ref eq, ref ge, ref gt, ref p2, ref lcl, ref ucl);
        Console.WriteLine($"{line},{string.Join(",", new[] { lt, le, eq, ge, gt, p2 }.Select(v => v.ToString("R", CultureInfo.InvariantCulture)))},{lcl},{ucl}");
        continue;
    }
    double D(int i) => double.Parse(p[i], CultureInfo.InvariantCulture);
    if (mode == "popsurvey")
    {
        var s = Cdc.CalculateSampleSizes(int.Parse(p[0]), D(1), D(2), D(3), int.Parse(p[4]));
        Console.WriteLine($"{line},{string.Join(",", s)}");
    }
    else
    {
        var r = Cdc.Calculate(D(0), D(1), D(2), D(3), D(4), D(5));
        Console.WriteLine($"{line},{string.Join(",", r.Select(x => x.ToString("R", CultureInfo.InvariantCulture)))}");
    }
}

static class Cdc
{
    public static int[] CalculateSampleSizes(int pop, double freq, double worst, double de, int clusters)
    {
        double[] percentiles = new double[] { 0.80, 0.90, 0.95, 0.97, 0.99, 0.999, 0.9999 };
        int[] sizes = new int[7];
        double d = Math.Abs(worst);
        double factor = freq * (100 - freq) / (d * d);
        for (int i = 0; i < percentiles.Length; i++)
        {
            double twoTail = ANorm(1 - percentiles[i]);
            double n = twoTail * twoTail * factor;
            double sampleSize = n / (1 + (n / pop));
            sizes[i] = (int)Math.Round(sampleSize);
            sizes[i] = (int)Math.Ceiling(de * (double)sizes[i] / (double)clusters);
        }
        return sizes;
    }

    // Cohort.xaml.cs Calculate(a, b, vr, v2, vor, v1): a = alpha, b = power,
    // vr = unexposed:exposed ratio, v2 = p unexposed, vor = OR, v1 = p exposed.
    public static double[] Calculate(double a, double b, double vr, double v2, double vor, double v1)
    {
        double Za = ANorm(a);
        double Zb = 0;
        if (b >= 1)
        {
            b = b / 100.0;
        }
        if (b < 0.5)
        {
            Zb = -ANorm(2.0 * b);
        }
        else
        {
            Zb = ANorm(2.0 - 2.0 * b);
        }
        if (vor != 0)
        {
            v1 = v2 * vor / (1.0 + v2 * (vor - 1.0));
        }
        double pbar = (v1 + vr * v2) / (1.0 + vr);
        double qbar = 1.0 - pbar;
        double vn = ((Math.Pow((Za + Zb), 2.0)) * pbar * qbar * (vr + 1.0)) / ((Math.Pow((v1 - v2), 2.0)) * vr);
        double vn1 = Math.Pow(((Za * Math.Sqrt((vr + 1.0) * pbar * qbar)) + (Zb * Math.Sqrt((vr * v1 * (1.0 - v1)) + (v2 * (1.0 - v2))))), 2.0) / (vr * Math.Pow((v2 - v1), 2.0));
        double vn2 = Math.Pow(Za * Math.Sqrt((vr + 1.0) * pbar * qbar) + Zb * Math.Sqrt(vr * v1 * (1.0 - v1) + v2 * (1.0 - v2)), 2.0) / (vr * Math.Pow(Math.Abs(v1 - v2), 2.0));
        vn2 = vn2 * Math.Pow((1.0 + Math.Sqrt(1.0 + 2.0 * (vr + 1.0) / (vn2 * vr * Math.Abs(v2 - v1)))), 2.0) / 4.0;
        return new double[] {
            Math.Ceiling(vn), Math.Ceiling(vn * vr), Math.Ceiling(vn) + Math.Ceiling(vn * vr),
            Math.Ceiling(vn1), Math.Ceiling(vn1 * vr), Math.Ceiling(vn1) + Math.Ceiling(vn1 * vr),
            Math.Ceiling(vn2), Math.Ceiling(vn2 * vr), Math.Ceiling(vn2) + Math.Ceiling(vn2 * vr),
        };
    }

    // ChiSquareControl.xaml.cs; ChiSquareResult replaced by a tuple.
    public static (double chi, double p, double[] ors) GetChiSquareForTrend(double[] col1, double[] col2, double[] col3)
    {
        double[] acrude = new double[col1.Length];
        double[] bcrude = new double[col1.Length];
        double[] mhORad = new double[col1.Length];
        double[] mhORbc = new double[col1.Length];
        double[] oddsRatios = new double[col1.Length];
        int levels = col1.Length;
        double ccrude = 0;
        double dcrude = 0;
        double ttot;
        double Vsum = 0;
        double V1sum = 0;
        double XMHchisq = 0;
        double T1 = 0;
        double T2 = 0;
        double T3 = 0;
        double n1 = 0;
        double n2 = 0;
        double n = 0;
        double OR = 1.0;
        double x, a, b, m;
        double abase = col2[0];
        double bbase = col3[0];
        ccrude += abase;
        dcrude += bbase;
        for (int t = 0; t < levels; t++)
        {
            x = col1[t];
            a = col2[t];
            b = col3[t];
            acrude[t] += a;
            bcrude[t] += b;
            m = a + b;
            T1 += a * x;
            T2 += m * x;
            T3 += m * x * x;
            n1 += a;
            n2 += b;
            n += a + b;
            OR = (a * bbase) / (b * abase);
            if (t > 0)
            {
                ttot = a + bbase + b + abase;
                mhORad[t] += a * bbase / ttot;
                mhORbc[t] += b * abase / ttot;
            }
            oddsRatios[t] = OR;
        }
        Vsum += (n1 * n2 * (n * T3 - (T2 * T2))) / (n * n * (n - 1));
        V1sum += T1 - ((n1 / n) * T2);
        XMHchisq += (V1sum * V1sum) / Vsum;
        return (XMHchisq, calcP(XMHchisq, 1), oddsRatios);
    }

    public static double calcP(double q, double df)
    {
        double j = 0.0;
        double k = 0.0;
        double l = 0.0;
        double m = 0.0;
        double pi = Math.PI;
        double absx = q;
        if (q < 0)
            absx = -q;
        if (q < 0.000000001 || df < 1.0)
            return 1.0;
        double rr = 1.0;
        int ii = (int)(df * 1);
        while (ii >= 2)
        {
            rr = rr * (double)(ii * 1.0);
            ii = ii - 2;
        }
        k = Math.Exp(Math.Floor((df + 1.0) * 0.5) * Math.Log(absx) - q * 0.5) / rr;
        if (k < 0.00001)
            return 0.0;
        if (Math.Floor(df * 0.5) == df * 0.5)
            j = 1.0;
        else j = Math.Sqrt(2.0 / q / pi);
        l = 1.0;
        m = 1.0;
        if (!Double.IsNaN(q) && !Double.IsInfinity(q))
        {
            while (m >= 0.00000001)
            {
                df = df + 2.0;
                m = m * q / df;
                l = l + m;
            }
        }
        return 1 - j * k * l;
    }

    static double ANorm(double p)
    {
        double v = 0.5;
        double dv = 0.5;
        double z = 0;
        while (dv > 1e-6)
        {
            z = 1.0 / v - 1.0;
            dv = dv / 2.0;
            if (Norm(z) > p) { v = v - dv; } else { v = v + dv; }
        }
        return z;
    }

    static double Norm(double z)
    {
        z = Math.Sqrt(z * z);
        double p = 1.0 + z * (0.04986735 + z * (0.02114101 + z * (0.00327763 + z * (0.0000380036 + z * (0.0000488906 + z * 0.000005383)))));
        p = p * p; p = p * p; p = p * p;
        return 1.0 / (p * p);
    }
}
