#if UNITY_EDITOR
using UnityEngine;

public partial class VisionPitch {
    void KeeperIntegrationTests(){
        void Require(bool ok,string why){
            if(!ok)throw new System.Exception("Keeper "+why);
        }
        void Press(float seconds){
            ShotInput(8,KeeperTab.center,true,false);
            keeperPress-=seconds;
            ShotInput(8,KeeperTab.center,false,true);
        }
        SelectLocation(0);
        var zones=new KeeperZone[KeeperZoneCount];
        Press(0);
        Require(!keeperOn && GetKeeperZones(zones)==0 && !keeper.gameObject.activeSelf,"disabled");
        for(int i=1;i<=4;i++){
            Press(.6f);
            Require(keeperOn && keeperProfile==i%4 && GetKeeperZones(zones)==14,"profile");
            for(int j=0;j<14;j++)Require(zones[j].id==j && zones[j].velocityA==Vector3.zero && zones[j].velocityB==Vector3.zero,"reset");
        }
        Require(ChestAnchor(GetKeeperZones(shotZones),out var chest),"chest");
        var v=Vector3.forward*8;
        var p=chest+Vector3.forward*.02f;
        var spin=Vector3.zero;
        Require(ResolveKeeperContact(p-v*StepTime,ref p,ref v,ref spin,StepTime,out _) && keeperCaught && v==Vector3.zero,"catch");
        Ready();
        // A glancing touch on the outer edge of the rightmost glove can still score.
        Shoot();
        ball.position=ends[3]+new Vector3(.218f,0,-.19f);
        speed=Vector3.forward*26;omega=Vector3.zero;
        clip.Clear();RecordShot();
        for(int i=0;i<100 && flying;i++)AdvanceShot(StepTime);
        Require(keeperHitTime>=0 && outcome=="GOAL","deflected goal "+outcome);
        BeginReplay();KeeperReplayTests();ExitReplay();Ready();
        var original=cam.transform.position;
        var rotation=cam.transform.rotation;
        float fov=cam.fieldOfView;
        void Frame(string name,float x,float z,float angle){
            cam.transform.position=new Vector3(x,1.2f,GoalZ+z);
            cam.transform.LookAt(new Vector3(x,.95f,GoalZ-.8f));
            cam.fieldOfView=angle;
            Capture("Build/Keeper"+name+".png");
        }
        Frame("Ready",0,-5.4f,29);
        netRenderer.enabled=false;
        Frame("Back",0,3.8f,29);
        netRenderer.enabled=true;
        aim=new Vector2(3,1);strength=.95f;technique=0;contact=Vector2.zero;
        Shoot();
        for(int i=0;i<130;i++)AdvanceShot(StepTime);
        Require(hips.x>.1f && ends[3].x>hips.x,"dive");
        Require(ends[3].x>keeperHead.x+.2f,"extended glove");
        Frame("Dive",1,-6,31);
        cam.transform.SetPositionAndRotation(original,rotation);
        cam.fieldOfView=fov;
        Ready();
        Debug.Log("KEEPER TESTS PASS");
    }
}
#endif
