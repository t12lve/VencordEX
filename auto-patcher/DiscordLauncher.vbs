' Lanceur 100% silencieux pour Discord + VencordEX Auto-Patch.
' Delegue a VencordEX.exe --service (auto-patch silencieux puis lancement de Discord).
Set WshShell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")

scriptDir = fso.GetParentFolderName(WScript.ScriptFullName)
exePath = fso.BuildPath(scriptDir, "VencordEX.exe")

' Repli sur le dossier AppData\Vencord si l'executable n'est pas a cote.
If Not fso.FileExists(exePath) Then
    appData = WshShell.ExpandEnvironmentStrings("%APPDATA%")
    exePath = fso.BuildPath(appData, "Vencord\VencordEX.exe")
End If

If Not fso.FileExists(exePath) Then
    WScript.Quit 1
End If

' Reconstitution fidele des arguments
Dim fullArgs, i
fullArgs = ""
For i = 0 To WScript.Arguments.Count - 1
    fullArgs = fullArgs & " """ & Replace(WScript.Arguments(i), """", "\""") & """"
Next

cmd = """" & exePath & """ --service" & fullArgs
WshShell.Run cmd, 0, False
