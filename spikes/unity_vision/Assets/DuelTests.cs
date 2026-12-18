#if UNITY_EDITOR
using UnityEngine;
public partial class VisionPitch {
    void DuelTests(){
        void Assert(bool ok,string why){if(!ok)throw new System.Exception("Duel "+why);}
        var initial=selectedPoint;
        StartDuel();
        CheckRunning();
        var left=DuelStick;
        var right=new Vector2(W*.69f,215);
        DuelTouch(2,right,true,false);
        DuelTouch(2,right-Vector2.up*118,false,true);
        Assert(!flying,"stray swipe");
        DuelTouch(4,new Vector2(W*.31f,140),true,false);
        Assert(carryFinger==-1,"off stick");
        DuelTouch(1,left,true,false);
        DuelTouch(1,left-Vector2.up*46,false,false);
        DuelTouch(2,SprintPad,true,false);
        Assert(SprintHeld && flickFinger<0,"hold sprint");
        DuelTouch(2,SprintPad-Vector2.up*18,false,true);
        Assert(!SprintHeld && !takingRun,"release without shot");
        DuelTouch(2,SprintPad,true,false);CancelFlick(2);
        Assert(!SprintHeld && carryFinger==1,"cancel sprint");
        var startPos=spot;
        for(int i=0;i<60;i++)StepCarry(carryInput,1f/60);
        Assert(spot.z>startPos.z+3 && ball.position==spot,"movement");
        Capture("Build/Dribble.png");
        DuelTouch(2,right,true,false);CancelFlick(2);
        DuelTouch(2,right-Vector2.up*118,false,true);
        Assert(!flying && carryInput.y>.9f,"cancel");
        for(int i=0;i<3;i++){
            var from=spot;
            if(i==1)DuelTouch(1,left,true,false);
            var origin=i==0?SprintPad:i==1?new Vector2(W*.28f,210):DuelScreen(ball.position)+Vector2.right*24;
            DuelTouch(2,origin,true,false);
            Assert(i==0?SprintHeld:flickFinger==2,"swipe claimed");
            if(i==1)DuelTouch(1,left,false,true);
            flickStart-=.16f;
            DuelTouch(2,origin+new Vector2(i==0?0:i==1?25:-25,-60),false,false);
            DuelTouch(2,origin-Vector2.up*120,false,true);
            Assert(takingRun && !flying && ball.position==from,"plant");
            var startBody=players[0].position;
            var direction=carryVelocity.normalized;
            RunUpStep(plantDuration*.5f);
            Assert(!flying && (i==0?Vector3.Dot(ball.position-from,direction)>.05f:ball.position==from),"wind up");
            if(i==0)Assert(Vector3.Dot(players[0].position-startBody,direction)>.05f,"continuous stride");
            RunUpStep(plantDuration*.5f);
            Assert(flying && technique==i && ball.position==spot && clip[0].position==spot && carryInput==Vector2.zero,"kick "+i);
            if(i==0){
                var contactBody=players[0].position;
                AdvanceShot(.08f);AdvanceShot(.08f);
                Assert(Vector3.Dot(players[0].position-contactBody,direction)>.1f,"running follow through");
            }
            for(int j=0;j<260 && flying;j++)AdvanceShot(.02f);
            AdvanceShot(.3f);
            Assert(!flying && outcome!="","finish");
            if(i==0){
                DuelTouch(3,right,true,false);
                Assert(replaying,"replay");
                DuelTouch(3,ReturnTab.center,true,false);
            }else DuelTouch(3,left,true,false);
            Assert(outcome=="" && !replaying && !flying,"restart");
        }
        DuelTouch(4,new Vector2(W/2,20),true,false);
        DuelTouch(4,new Vector2(W/2,160),false,true);
        Assert(!duel && selectedPoint==initial && page==Page.Menu,"exit");
        CheckMarker();
        Debug.Log("DUEL TESTS PASS");
    }
}
#endif
