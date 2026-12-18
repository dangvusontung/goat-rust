using System;
using System.IO;
using UnityEngine;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;

public static class DrillBuild
{
    static VisionPitch Scene()
    {
        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        var game = new GameObject("GOAT Vision").AddComponent<VisionPitch>();
        game.surface = AssetDatabase.LoadAssetAtPath<Material>("Assets/Surface.mat");
        if (!game.surface)
        {
            game.surface = new Material(Shader.Find("Standard"));
            AssetDatabase.CreateAsset(game.surface, "Assets/Surface.mat");
        }
        EditorSceneManager.SaveScene(scene, "Assets/Drill.unity");
        EditorBuildSettings.scenes = new[]{new EditorBuildSettingsScene("Assets/Drill.unity", true)};
        return game;
    }

    public static void MomentPreview()
    {
        var game = Scene();
        game.Init();
        game.MomentTests(true);
    }

    public static void LiveTapPreview()
    {
        var game = Scene();
        game.Init();
        game.LiveTapTests();
        game.RecordLiveTaps();
    }

    public static void Test()
    {
        var game = Scene();
        game.Init();
        game.Capture();
        game.SmokeTest();
        game.ShotTests();
        game.Cover();
        game.CareerTests();
        game.MomentTests();
        game.LiveTapTests();
        Debug.Log("DRILL PASS " + SystemInfo.graphicsDeviceName);
    }

    public static void iOS()
    {
        Scene();
        PlayerSettings.stripEngineCode = false;
        PlayerSettings.SetApplicationIdentifier(UnityEditor.Build.NamedBuildTarget.iOS,"com.goatlab.unityvision");
        PlayerSettings.defaultInterfaceOrientation = UIOrientation.LandscapeLeft;
        var result = BuildPipeline.BuildPlayer(new[]{"Assets/Drill.unity"}, "Build/iOS", BuildTarget.iOS, BuildOptions.None);
        if(result.summary.result!=BuildResult.Succeeded)throw new Exception("iOS export failed");
    }

    public static void Android()=>PackageAndroid(false);
    public static void Emulator()=>PackageAndroid(true);
    static void PackageAndroid(bool emulator)
    {
        Scene();
        // Runtime primitives require components that are absent from the empty scene.
        PlayerSettings.stripEngineCode = false;
        PlayerSettings.companyName = "GoatLab";
        PlayerSettings.productName = "GOAT Vision 3D";
        PlayerSettings.SetApplicationIdentifier(UnityEditor.Build.NamedBuildTarget.Android, "com.goatlab.unityvision");
        PlayerSettings.defaultInterfaceOrientation = UIOrientation.LandscapeLeft;
        PlayerSettings.Android.minSdkVersion = AndroidSdkVersions.AndroidApiLevel26;
        PlayerSettings.Android.targetSdkVersion = (AndroidSdkVersions)36;
        PlayerSettings.SetScriptingBackend(UnityEditor.Build.NamedBuildTarget.Android,ScriptingImplementation.IL2CPP);
        PlayerSettings.Android.targetArchitectures = emulator ? AndroidArchitecture.X86_64 : AndroidArchitecture.ARM64;
        var result = BuildPipeline.BuildPlayer(new[]{"Assets/Drill.unity"}, emulator ? "Build/Vision-x86_64.apk" : "Build/Vision.apk", BuildTarget.Android, BuildOptions.None);
        if (result.summary.result != BuildResult.Succeeded) throw new Exception("Android build failed");
    }
}
