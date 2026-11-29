' Linux port shims for Microsoft.VisualBasic.Compatibility (VB6), which is .NET Framework only.
' Only the members the linked StatisticsRepository files use are provided.
Imports System.Linq

Public Module VB6
    Public Function Format(ByVal expression As Object, Optional ByVal style As String = "") As String
        Return Microsoft.VisualBasic.Strings.Format(expression, style)
    End Function

    Public Function CopyArray(ByVal src As System.Array) As System.Array
        If src Is Nothing Then Return Nothing
        Return CType(src.Clone(), System.Array)
    End Function

    Public Function TabLayout(ByVal ParamArray args() As Object) As String
        Return String.Join(vbTab, args.Select(Function(a) If(a Is Nothing, "", a.ToString())))
    End Function
End Module

' Strat2X2.vb uses the module-level dist1 that upstream declares in EICoxGlobals.vb.
Public Module LinuxStatGlobals
    Public dist1 As New statlib
End Module

' Table.vb assigns the module-level context that upstream declares in EICoxLoadData.vb.
Public Module LinuxAnalysisGlobals
    Public context As EpiInfo.Plugin.IAnalysisStatisticContext
End Module
