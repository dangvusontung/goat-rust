#if UNITY_EDITOR
using UnityEngine;

public partial class VisionPitch {
    // Called once per shooting position, immediately after BeginReplay.
    void KeeperReplayTests(){
        void Check(bool ok,string message){
            if(!ok)throw new System.Exception($"Keeper replay {location}: {message}");
        }
        var expected=new Vector3[4];
        void CheckPoints(FourPoints record,Vector3[] actual,string group){
            record.Restore(expected);
            for(int i=0;i<4;i++)
                Check(Vector3.Distance(expected[i],actual[i])<.001f,group+" "+i);
        }
        void CheckPose(Sample s){
            Check(Vector3.Distance(ball.position,s.position)<.001f,"ball");
            Check(Quaternion.Angle(ball.rotation,s.rotation)<.1f,"ball rotation");
            if(!keeperOn)return;
            Check(Vector3.Distance(hips,s.hips)<.001f,"hips");
            Check(Vector3.Distance(neck,s.neck)<.001f,"neck");
            Check(Vector3.Distance(keeperHead,s.head)<.001f,"head");
            Check(Quaternion.Angle(keeperTilt,s.tilt)<.1f,"tilt");
            CheckPoints(s.roots,roots,"root");
            CheckPoints(s.joints,joints,"joint");
            CheckPoints(s.ends,ends,"tip");
        }
        Check(replaying && clip.Count>1,"missing clip");
        int originalView=view,originalRate=rate,count=clip.Count;
        var before=live;
        var beforeSpeed=speed;
        var beforeSpin=omega;
        float age=pulseAge;
        int scoring=goals,kicks=attempts;
        rate=2; // 0.125x
        PlayClip(.08f);
        Check(Mathf.Abs(cursor-.01f)<.00001f,"slow motion");
        for(int j=0;j<views.Length;j++){
            CameraAngle(j);
            foreach(int i in new[]{count-1,endFrame,0,endFrame/2}){
                var s=clip[i];
                Seek(s.time);
                CheckPose(s);
            }
        }
        int mid=Mathf.Clamp(endFrame-1,0,count-2);
        var a=clip[mid];var b=clip[mid+1];
        Seek((a.time+b.time)*.5f);
        if(keeperOn){
            Check(Vector3.Distance(ends[2],(a.ends.c+b.ends.c)*.5f)<.001f,"left glove interpolation");
            Check(Vector3.Distance(ends[3],(a.ends.d+b.ends.d)*.5f)<.001f,"right glove interpolation");
        }
        if(keeperOn&&keeperHitTime>=0){
            Seek(keeperHitTime);
            Check(ShowKeeperHit,"missing contact");
            rate=3;
            Check(!ShowKeeperHit,"contact at normal speed");
            rate=2;
            if(keeperHitTime>.001f){
                Seek(keeperHitTime-.001f);
                Check(!ShowKeeperHit,"premature contact");
            }
        }else Check(!ShowKeeperHit,"unexpected contact");
        ExitReplay();
        CheckPose(before);
        Check(clock==before.time&&pulseAge==age&&speed==beforeSpeed&&omega==beforeSpin,"simulation changed");
        Check(clip.Count==count&&goals==scoring&&attempts==kicks,"score or recording changed");
        rate=originalRate;view=originalView;
        BeginReplay();
        Check(cursor==0&&!paused&&replaying,"replay restart");
        CheckPose(clip[0]);
    }
}
#endif
