// Reference oracle for StatCalc's sample-size calculators.
// The functions in class Cdc are copied verbatim from CDC's WPF controls
// (which cannot be built on Linux):
//   CalculateSampleSizes, ANorm, Norm  <- EpiDashboard/StatCalc/PopulationSurvey.xaml.cs
//   Calculate (cohort)                 <- EpiDashboard/StatCalc/Cohort.xaml.cs
// Only the lines that wrote to text boxes were changed to return the values.
//
//   dotnet run -- popsurvey < "pop,freq,margin,de,clusters"
//   dotnet run -- cohort    < "alpha,power,ratio,pUnexposed,oddsRatio,pExposed"
//       (proportions as fractions; oddsRatio 0 means "use pExposed")
using System.Globalization;
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;

string mode = args.Length > 0 ? args[0] : "popsurvey";
var header = mode switch
{
    "popsurvey" => "pop,freq,margin,de,clusters,n80,n90,n95,n97,n99,n999,n9999",
    "cohort" => "alpha,power,ratio,p2,or,p1,kelsey1,kelsey2,kelseyTotal,fleiss1,fleiss2,fleissTotal,fleissCC1,fleissCC2,fleissCCTotal",
    _ => throw new ArgumentException("mode must be popsurvey or cohort"),
};
Console.WriteLine(header);
string line;
while ((line = Console.ReadLine()) != null)
{
    line = line.Trim();
    if (line.Length == 0 || line.StartsWith("#")) continue;
    var p = line.Split(',');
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
