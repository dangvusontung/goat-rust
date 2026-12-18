#if UNITY_EDITOR
using UnityEngine;
public partial class VisionPitch {
    void CheckMarker(){
        StartDuel(false,true);
        void Check(bool ok,string label){
            if(!ok)throw new System.Exception("Centre back "+label);
        }
        var start=centreBack.position;
        StepCarry(Vector2.zero,1);
        Check(centreBack.position==start,"wait for first touch");
        for(int sample=0;sample<2;sample++){
            ResetDuel();
            for(int i=0;i<(sample==0?102:264);i++){
                var input=Vector2.up;
                if(sample==1){
                    if(i>=25 && i<52)input=new Vector2(-.52f,.85f);
                    if(i==52)DuelTouch(8,SprintPad,true,false);
                    if(i>=52 && i<84)input=new Vector2(.86f,.51f);
                    if(i>=84)input=new Vector2(-.23f,.97f);
                    if(i==161){
                        aim=new Vector2(2.7f,1.05f);
                        strength=.9f;technique=0;contact=new Vector2(0,.12f);
                        FireFlick();
                    }
                }
                if(carryResult==""){
                    if(takingRun)RunUpStep(1f/60);
                    else if(flying || outcome!="")AdvanceShot(1f/60);
                    else StepCarry(input,1f/60);
                }
                if(sample==1 && i==78)
                    Check(challengeTime>0 && centreBack.velocity.x<0 && carryVelocity.x>0,"wrong-footed");
            }
            if(sample==0)Check(carryResult=="MẤT BÓNG","direct approach");
            else Check(carryResult=="" && outcome!="" && outcome!="BLOCK","cut and shoot");
            Debug.Log($"MARKER sample {sample} {carryResult} shot {outcome}");
        }
        BeginReplay();
        Seek(0);
        Check(replaying && Vector3.Distance(markerBones[0].position,clip[0].defender.position)<.2f,"replay");
        ExitReplay();
        ResetDuel();
        Check(centreBack.position==start && challengeTime==0,"reset");
        var hit=centreBack.position+Vector3.up;
        Check(MarkerContact(hit-Vector3.forward,ref hit,true),"body block");
        LeaveDuel();
        Check(!markerBones[0].gameObject.activeSelf,"leave");
    }
}
#endif
