// Reference oracle for StatCalc "Population survey".
// CalculateSampleSizes, ANorm and Norm are copied verbatim from
// EpiDashboard/StatCalc/PopulationSurvey.xaml.cs (that file is WPF and cannot
// be built on Linux, so the three pure functions are lifted out here).
//
//   stdin lines "pop,freq,margin,de,clusters" -> CSV: inputs + 7 sizes
//   (confidence 80, 90, 95, 97, 99, 99.9, 99.99 %)
using System.Globalization;
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;

Console.WriteLine("pop,freq,margin,de,clusters,n80,n90,n95,n97,n99,n999,n9999");
string line;
while ((line = Console.ReadLine()) != null)
{
    line = line.Trim();
    if (line.Length == 0 || line.StartsWith("#")) continue;
    var p = line.Split(',');
    int pop = int.Parse(p[0]);
    double freq = double.Parse(p[1]), margin = double.Parse(p[2]), de = double.Parse(p[3]);
    int clusters = int.Parse(p[4]);
    var s = Cdc.CalculateSampleSizes(pop, freq, margin, de, clusters);
    Console.WriteLine($"{line},{string.Join(",", s)}");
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
