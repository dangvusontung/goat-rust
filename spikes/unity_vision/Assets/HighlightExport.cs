using System;
using UnityEngine;

public partial class VisionPitch {
#if UNITY_ANDROID && !UNITY_EDITOR
    Rect VideoTab=>new Rect(SaveTab.x,SaveTab.yMax+5,SaveTab.width,39);
    string videoLabel="LƯU MP4";
    const int VideoWidth=1280,VideoHeight=640;
    AndroidJavaObject writer;
    Texture2D videoPixels;
    RenderTexture videoTarget;
    sbyte[] rgba;
    float savedCursor;
    bool returnToShot,wasPaused;
    int videoFrame,videoCount,exportView=-1;

    void StartVideo(){
        if(writer!=null || exportView==view || clip.Count<2)return;
        returnToShot=!replaying;
        savedCursor=cursor;
        wasPaused=paused;
        try{
            if(returnToShot)BeginReplay();
            paused=true;
            using(var unity=new AndroidJavaClass("com.unity3d.player.UnityPlayer"))
            using(var activity=unity.GetStatic<AndroidJavaObject>("currentActivity"))
                writer=new AndroidJavaObject("com.goatlab.video.HighlightVideo",activity,VideoWidth,VideoHeight);
            videoTarget=new RenderTexture(VideoWidth,VideoHeight,24);
            videoPixels=new Texture2D(VideoWidth,VideoHeight,TextureFormat.RGBA32,false);
            rgba=new sbyte[VideoWidth*VideoHeight*4];
            videoFrame=0;
            videoCount=Mathf.CeilToInt(Duration*30)+1;
            Release();
        }catch(Exception e){
            Debug.LogException(e);
            EndVideo(false);
        }
    }

    void EncodeVideoFrame(){
        var previous=RenderTexture.active;
        var target=cam.targetTexture;
        try{
            cam.targetTexture=videoTarget;
            if(videoFrame==0)CameraAngle(view);
            Seek(videoFrame/30f);
            LateUpdate();
            cam.Render();
            RenderTexture.active=videoTarget;
            videoPixels.ReadPixels(new Rect(0,0,VideoWidth,VideoHeight),0,0,false);
            videoPixels.GetRawTextureData<sbyte>().CopyTo(rgba);
            writer.Call("frame",rgba);
            videoFrame++;
            videoLabel=$"ĐANG LƯU {videoFrame*100/videoCount}%";
            if(videoFrame==videoCount)writer.Call("finish");
        }catch(Exception e){
            Debug.LogException(e);
            videoFrame=-1;
        }finally{
            cam.targetTexture=target;
            RenderTexture.active=previous;
        }
        if(videoFrame<0 || videoFrame==videoCount)EndVideo(videoFrame==videoCount);
    }

    void EndVideo(bool success){
        try{writer?.Call("close");}catch(Exception e){Debug.LogException(e);}
        writer?.Dispose();
        writer=null;
        if(videoTarget){videoTarget.Release();Destroy(videoTarget);}
        if(videoPixels)Destroy(videoPixels);
        rgba=null;
        if(returnToShot)ExitReplay();
        else{
            CameraAngle(view);
            Seek(savedCursor);
            paused=wasPaused;
        }
        if(success)exportView=view;
        videoLabel=success?"ĐÃ LƯU MP4":"LỖI · THỬ LẠI";
    }
#endif
}
