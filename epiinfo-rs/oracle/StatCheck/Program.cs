// Reference oracle: runs CDC's own VB.NET 2x2 code (StatisticsRepository.cTable.SigTable)
// and prints the results so the Rust port can be checked against them.
//
//   dotnet run --project StatCheck                 -> one table (46 29 17 33), key=value lines
//   dotnet run --project StatCheck -- 12 5 3 9     -> that table, key=value lines
//   dotnet run --project StatCheck -- --csv < in   -> stdin lines "a,b,c,d[,conf]" -> CSV on stdout
using System.Globalization;
using System.Reflection;

CultureInfo.DefaultThreadCurrentCulture = CultureInfo.InvariantCulture;
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;

var fields = typeof(StatisticsRepository.cTable.SingleTableResults)
    .GetFields(BindingFlags.Public | BindingFlags.Instance)
    .Where(f => f.Name != "ErrorMessage")
    .ToArray();

static string Fmt(object v) => v switch
{
    null => "",
    double d => d.ToString("R", CultureInfo.InvariantCulture),
    _ => Convert.ToString(v, CultureInfo.InvariantCulture) ?? "",
};

if (args.Length == 1 && args[0] == "--csv")
{
    Console.WriteLine("a,b,c,d,conf," + string.Join(",", fields.Select(f => f.Name)));
    string? line;
    while ((line = Console.ReadLine()) != null)
    {
        line = line.Trim();
        if (line.Length == 0 || line.StartsWith("#")) continue;
        var p = line.Split(',').Select(s => double.Parse(s, CultureInfo.InvariantCulture)).ToArray();
        double conf = p.Length > 4 ? p[4] : 0.95;
        object r = new StatisticsRepository.cTable().SigTable(p[0], p[1], p[2], p[3], conf);
        Console.WriteLine($"{Fmt(p[0])},{Fmt(p[1])},{Fmt(p[2])},{Fmt(p[3])},{Fmt(conf)}," +
            string.Join(",", fields.Select(f => Fmt(f.GetValue(r)))));
    }
    return;
}

var a = args.Length == 4 ? args.Select(s => double.Parse(s, CultureInfo.InvariantCulture)).ToArray()
                         : new double[] { 46, 29, 17, 33 };
object res = new StatisticsRepository.cTable().SigTable(a[0], a[1], a[2], a[3], 0.95);
foreach (var f in res.GetType().GetFields())
    Console.WriteLine($"{f.Name}={Fmt(f.GetValue(res))}");
