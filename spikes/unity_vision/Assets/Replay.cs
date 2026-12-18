using System.Collections.Generic;
using UnityEngine;

public partial class VisionPitch
{
    // Four slots in simulation order. Value copies keep the 240 Hz clip independent
    // of the live joint arrays without allocating three arrays per tick.
    [System.Serializable]
    struct FourPoints {
        public Vector3 a,b,c,d;
        public FourPoints(Vector3[] points){
            a=points[0];b=points[1];c=points[2];d=points[3];
        }
        public void Restore(Vector3[] points){
            points[0]=a;points[1]=b;points[2]=c;points[3]=d;
        }
        public static FourPoints Blend(FourPoints p,FourPoints q,float u)=>new FourPoints{
            a=Vector3.Lerp(p.a,q.a,u),b=Vector3.Lerp(p.b,q.b,u),
            c=Vector3.Lerp(p.c,q.c,u),d=Vector3.Lerp(p.d,q.d,u)
        };
    }
    [System.Serializable]
    struct Sample {
        public float time,pulse;
        public MarkerPose defender;
        public Vector3 position,hips,neck,head;
        public Quaternion rotation,tilt;
        public FourPoints roots,joints,ends;
    }
    readonly List<Sample> clip=new List<Sample>(1152);
    float arrival,cursor;
    bool replaying,paused,resumeAfterSeek;
    int view,rate,scrubFinger=-1;
    static readonly float[] rates={.25f,.5f,.125f,1f};
    static readonly string[] views={"TRÊN CAO","NGANG SÂN","SAU GÔN"};
    Sample live;
    Vector3 originalEye;
    Quaternion originalRotation;
    float originalFov;
    MeshRenderer netRenderer;
    int endFrame;
    float Duration=>clip[clip.Count-1].time;

    Sample Snapshot()=>new Sample{
        defender=hasMarker?centreBack:default,
        position=ball.position,rotation=ball.rotation,time=clock,pulse=netHit?pulseAge:-1,
        hips=hips,neck=neck,head=keeperHead,tilt=keeperTilt,
        roots=new FourPoints(roots),joints=new FourPoints(joints),ends=new FourPoints(ends)
    };
    void RecordShot(){
        if(clip.Count==0 || clock>clip[clip.Count-1].time)clip.Add(Snapshot());
    }
    void BeginReplay(){
        if(clip.Count<2 || flying)return;
        Release();
        live=Snapshot();
        originalEye=cam.transform.position;
        originalRotation=cam.transform.rotation;
        originalFov=cam.fieldOfView;
        endFrame=clip.FindIndex(s=>s.time>=arrival);
        if(endFrame<0)endFrame=clip.Count-1;
        replaying=true;paused=false;cursor=0;
        CameraAngle(view);
        Seek(0);
    }
    void ExitReplay(){
        replaying=false;Release();
        cam.orthographic=false;cam.fieldOfView=originalFov;
        cam.transform.SetPositionAndRotation(originalEye,originalRotation);
        netRenderer.enabled=true;
        ApplyPose(live);
    }
    void ApplyPose(Sample s){
        if(freeKick)PoseWall(s.time);
        if(hasMarker)PoseMarker(s.defender);
        ball.SetPositionAndRotation(s.position,s.rotation);
        PoseStriker(s.time);
        if(keeperOn){
            hips=s.hips;neck=s.neck;keeperHead=s.head;keeperTilt=s.tilt;
            s.roots.Restore(roots);s.joints.Restore(joints);s.ends.Restore(ends);
            SyncPosterKeeper();
        }
        // Keep the simulation clock, AI state and net age frozen during playback.
        if(s.pulse>=0 && s.pulse<PulseDuration){
            float age=pulseAge;
            pulseAge=s.pulse;Ripple();pulseAge=age;
        }
        else {
            System.Array.Copy(knots,deformed,knots.Length);
            UploadNet();
        }
    }
    void Seek(float time){
        cursor=Mathf.Clamp(time,0,Duration);
        int a=0,b=clip.Count-1;
        while(b-a>1){
            int m=(a+b)/2;
            if(clip[m].time<=cursor)a=m;else b=m;
        }
        var first=clip[a];var next=clip[b];
        float u=Mathf.InverseLerp(first.time,next.time,cursor);
        if(u<=0){ApplyPose(first);return;}
        if(u>=1){ApplyPose(next);return;}
        var s=first;
        s.time=cursor;
        if(hasMarker)s.defender=MarkerPose.Blend(first.defender,next.defender,u);
        s.position=Vector3.Lerp(first.position,next.position,u);
        s.rotation=Quaternion.Slerp(first.rotation,next.rotation,u);
        s.hips=Vector3.Lerp(first.hips,next.hips,u);
        s.neck=Vector3.Lerp(first.neck,next.neck,u);
        s.head=Vector3.Lerp(first.head,next.head,u);
        s.tilt=Quaternion.Slerp(first.tilt,next.tilt,u);
        s.roots=FourPoints.Blend(first.roots,next.roots,u);
        s.joints=FourPoints.Blend(first.joints,next.joints,u);
        s.ends=FourPoints.Blend(first.ends,next.ends,u);
        if(next.pulse>=0)s.pulse=next.pulse-(next.time-cursor);
        ApplyPose(s);
    }
    void PlayClip(float dt){
        if(paused)return;
        Seek(cursor+dt*rates[rate]);
        if(cursor>=Duration)paused=true;
    }
    void CameraAngle(int index){
#if UNITY_ANDROID && !UNITY_EDITOR
        if(index!=view)videoLabel="LƯU MP4";
#endif
        view=index;
        netRenderer.enabled=view!=2;
        cam.orthographic=view!=2;
        var end=clip[endFrame].position;
        Vector3 direction=Vector3.ProjectOnPlane(end-spot,Vector3.up);
        if(direction.sqrMagnitude<.01f)direction=Vector3.forward;
        Vector3 right=direction.normalized;
        Vector3 across=Vector3.Cross(Vector3.up,right);
        Vector3 middle=(end+spot)*.5f;
        // Both orthographic views put the launch at left, the goal at right.
        if(view==2){
            Vector3 eye=new Vector3(0,1.28f,GoalZ+3.2f);
            cam.fieldOfView=75;
            cam.transform.SetPositionAndRotation(eye,Quaternion.LookRotation(new Vector3(0,1.25f,GoalZ-3)-eye));
        }else{
            var rotation=view==0?Quaternion.LookRotation(Vector3.down,-across)
                :Quaternion.LookRotation(-across+Vector3.down*.32f,Vector3.up);
            float minY=0,maxY=0;
            for(int i=0;i<=endFrame;i++){
                float y=Vector3.Dot(clip[i].position-middle,rotation*Vector3.up);
                minY=Mathf.Min(y,minY);maxY=Mathf.Max(y,maxY);
            }
            middle+=rotation*Vector3.up*((minY+maxY)*.5f);
            cam.orthographicSize=Mathf.Max(4.3f,(maxY-minY+2.5f)*.8f,(direction.magnitude+5f)/(2*cam.aspect));
            cam.transform.SetPositionAndRotation(middle-rotation*Vector3.forward*(view==0?19:5),rotation);
        }
        UploadNet();
    }
    Rect ReplayButton=>new Rect(HudLeft,77,141,43);
    float AngleSpacing=>Mathf.Min(105,(HudRight-HudLeft-218)/3);
    Rect AngleTab(int i)=>new Rect(HudCenter+(i-1.5f)*AngleSpacing+2,14,AngleSpacing-4,39);
    Rect ReturnTab=>new Rect(HudRight-100,14,100,39);
    Rect PauseTab=>new Rect(HudLeft,339,96,41);
    Rect RateTab=>new Rect(HudRight-84,339,84,41);
    Rect Timeline=>new Rect(HudLeft+114,337,HudRight-HudLeft-216,46);
    void ReplayInput(int id,Vector2 p,bool down,bool up){
        if(up){
            if(id==scrubFinger){scrubFinger=-1;paused=!resumeAfterSeek || cursor>=Duration;}
            return;
        }
        if(down){
            if(ReturnTab.Contains(p)){ExitReplay();return;}
            if(SaveTap(p))return;
            for(int i=0;i<3;i++)if(AngleTab(i).Contains(p)){CameraAngle(i);return;}
            if(RateTab.Contains(p)){rate=(rate+1)%rates.Length;return;}
            if(PauseTab.Contains(p)){
                if(cursor>=Duration){Seek(0);paused=false;}else paused=!paused;
                return;
            }
            if(Timeline.Contains(p)){scrubFinger=id;resumeAfterSeek=!paused;paused=true;}
        }
        if(scrubFinger==id)Seek(Duration*Mathf.InverseLerp(Timeline.x,Timeline.xMax,p.x));
    }
    Vector2 ProjectReplay(Vector3 p){
        var uv=cam.WorldToViewportPoint(p);
        return new Vector2(W*uv.x,400*(1-uv.y));
    }
    bool ShowKeeperHit=>keeperOn && rates[rate]<1 && keeperHitTime>=0
        && cursor>=keeperHitTime && cursor-keeperHitTime<.14f;
    void ReplayHud(){
        Vector2 a=ProjectReplay(spot),b=ProjectReplay(clip[endFrame].position);
        int count=Mathf.Clamp((int)(Vector2.Distance(a,b)/11),8,120);
        for(int i=0;i<=count;i++)Spot(Vector2.Lerp(a,b,i/(float)count),1.6f,HudCream);
        var trace=HudGold;
        for(int i=0;i<=endFrame && clip[i].time<=cursor;i+=2)
            Spot(ProjectReplay(clip[i].position),1.8f,trace);
        Vector2 now=ProjectReplay(ball.position);
        if(cursor<=arrival){
            for(int i=0;i<18;i++){
                float angle=i*Mathf.PI/9;
                Spot(now+new Vector2(Mathf.Cos(angle),Mathf.Sin(angle))*10,2.5f,trace);
            }
        }
        if(ShowKeeperHit){
            var contact=ProjectReplay(keeperHitPoint);
            Spot(contact,9,HudInk);Spot(contact,7,HudCream);Spot(contact,4,HudCoral);
        }
        for(int i=0;i<3;i++)Tag(AngleTab(i),views[i],view==i,13);
        Tag(ReturnTab,viewingHighlight?"THƯ VIỆN":"SÚT TIẾP   ›");
        DrawSave();
        Tag(new Rect(HudLeft,14,100,39),Vietnamese[technique],false,13);

        Fill(new Rect(0,329,W,71),HudInk);
        Fill(new Rect(0,329,W,2),HudCoral);
        HudHalftone(new Rect(0,331,HudLeft+101,69),HudMint,.16f);
        Tag(PauseTab,cursor>=Duration?"XEM LẠI":paused?"PHÁT":"TẠM DỪNG",true,13);
        HudPaper(RateTab,HudField);
        HudType(RateTab,rates[rate].ToString("0.###")+"×",HudCream,16);
        var line=new Rect(Timeline.x,349,Timeline.width,5);
        Fill(line,HudField);
        for(int i=0;i<=10;i++)
            Fill(new Rect(line.x+line.width*i/10,343,1,i%5==0?10:5),HudMint);
        line.width*=cursor/Duration;Fill(line,trace);
        Spot(new Vector2(line.xMax,line.center.y),15,trace);
        Spot(new Vector2(line.xMax,line.center.y),7,HudInk);
        float x=Timeline.x;
        for(int j=0;j<3;j++)Spot(new Vector2(x+3+j*5,372),3,HudCream);
        HudType(new Rect(x+18,360,79,24),"Đường thẳng",HudCream,11,TextAnchor.MiddleLeft);
        Fill(new Rect(x+98,370,14,4),trace);
        HudType(new Rect(x+118,360,66,24),"Quỹ đạo",trace,11,TextAnchor.MiddleLeft);
        HudType(new Rect(Timeline.xMax-100,360,100,24),$"{cursor:0.00} / {Duration:0.00} s",HudCream,11,TextAnchor.MiddleRight);
    }
}
