// Batchmode entry point: build the macOS arm64 player with IL2CPP (release) and Burst
// ahead of time (-executeMethod BenchBuild.Build -buildOut PATH).
using System.IO;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;
using UnityEngine;

public static class BenchBuild
{
    public static void Build()
    {
        string to = Bench.Argument("-buildOut");
        var target = NamedBuildTarget.Standalone;
        PlayerSettings.SetScriptingBackend(target, ScriptingImplementation.IL2CPP);
        PlayerSettings.SetIl2CppCompilerConfiguration(target, Il2CppCompilerConfiguration.Release);
        PlayerSettings.allowUnsafeCode = true;
        EditorUserBuildSettings.SetPlatformSettings("OSXUniversal", "Architecture", "ARM64");
        const string scene = "Assets/Bench.unity";
        if (!File.Exists(scene))
            EditorSceneManager.SaveScene(EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single), scene);
        var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions
        {
            scenes = new[] { scene },
            locationPathName = to,
            target = BuildTarget.StandaloneOSX,
            options = BuildOptions.None,
        });
        Debug.Log("BENCH BUILD " + report.summary.result + " " + report.summary.totalErrors + " errors, " + to);
        EditorApplication.Exit(report.summary.result == BuildResult.Succeeded ? 0 : 1);
    }
}
