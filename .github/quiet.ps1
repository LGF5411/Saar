# "Do not disturb" in Windows: read it, or set it with -Set (the check uses the same undocumented IQuietHoursSettings as Saar).
param([string]$Set)
Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("6BFF4732-81EC-4FFB-AE67-B6C1BC29631F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IQuietHoursSettings {
  [return: MarshalAs(UnmanagedType.LPWStr)] string GetProfile();
  void SetProfile([MarshalAs(UnmanagedType.LPWStr)] string id);
}
public static class Quiet {
  static IQuietHoursSettings Open() { return (IQuietHoursSettings)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("F53321FA-34F8-4B7F-B9A3-361877CB94CF"))); }
  public static string Get() { return Open().GetProfile(); }
  public static void Set(string id) { Open().SetProfile(id); }
}
"@
if ($Set) { [Quiet]::Set("Microsoft.QuietHoursProfile.$Set") }
"quiet profile: $([Quiet]::Get())"
