using UnityEngine;

public partial class VisionPitch {
    static void SyncRefreshRate(){
        int hz=(int)System.Math.Ceiling(Screen.currentResolution.refreshRateRatio.value);
        int target=hz>0?hz:-1;
        if(Application.targetFrameRate!=target)Application.targetFrameRate=target;
    }
    readonly float[] frameMs=new float[1200];
    int framesMeasured,hudFrames,movingFrames,shotFrames,collectionsAtStart;
    float measuredSeconds,hudSeconds;
    double previousTick;
    string frameMode,frameLabel;

    void ResetFrameStats(){
        previousTick=0;frameLabel=null;frameMode=null;
        framesMeasured=hudFrames=movingFrames=shotFrames=0;
        measuredSeconds=hudSeconds=0;
    }
    void ReportFrameWindow(){
        if(framesMeasured==0)return;
        int collections=System.GC.CollectionCount(0);
        System.Array.Sort(frameMs,0,framesMeasured);
        float p95=frameMs[Mathf.CeilToInt(framesMeasured*.95f)-1];
        Debug.Log($"GOAT FPS {frameMode} avg={framesMeasured/measuredSeconds:F1} p95ms={p95:F1} maxms={frameMs[framesMeasured-1]:F1} frames={framesMeasured} moving={movingFrames} shooting={shotFrames} seconds={measuredSeconds:F2} gc={collections-collectionsAtStart}");
        framesMeasured=movingFrames=shotFrames=0;
        measuredSeconds=0;
        collectionsAtStart=collections;
    }
    void MeasureFrames(){
        string mode=tacticalActive?tacticalView:replaying?"replay":freeKick?"free-kick":duel?"duel":shooting?"shots":"3v3";
        double now=Time.realtimeSinceStartupAsDouble;
        double delta=now-previousTick;
        bool valid=previousTick>0 && delta>0;
        previousTick=now;
        // Include the first frame of each camera move: it also pays for the
        // native call and any deserialization performed during the handoff.
        if(mode!=frameMode){
            ReportFrameWindow();
            frameMode=mode;
            collectionsAtStart=System.GC.CollectionCount(0);
        }
        if(!valid)return;
        float seconds=(float)delta;
        frameMs[framesMeasured++]=seconds*1000;
        measuredSeconds+=seconds;
        if(duel && !freeKick && !replaying && !flying && outcome=="" && carryVelocity.sqrMagnitude>.01f)movingFrames++;
        if(flying||takingRun)shotFrames++;
        hudSeconds+=seconds;hudFrames++;
        if(hudSeconds>=1){
            SyncRefreshRate();
            frameLabel=$"{hudFrames/hudSeconds:F0} FPS";
            hudSeconds=0;hudFrames=0;
        }
        if(measuredSeconds>=5 || framesMeasured==frameMs.Length)ReportFrameWindow();
    }
    void DrawFrameStats(){
        if(frameLabel==null)return;
        var r=new Rect(HudRight-64,duel&&!replaying?14:54,64,18);
        if(!duel && !replaying)r=new Rect(HudLeft,53,64,18);
        HudPaper(r,HudInk);HudType(r,frameLabel,HudMint,11);
    }
}
