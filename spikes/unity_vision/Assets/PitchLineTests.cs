#if UNITY_EDITOR
using UnityEngine;
public partial class VisionPitch {
    void CheckPitchLines(){
        void Check(bool ok,string label){
            if(!ok)throw new System.Exception("Pitch "+label);
        }
        void Roll(float x,float depth,Vector3 dir){
            PlacePoint(new Vector2(x,depth),-1);BeginCarry();
            rollVelocity=dir*5;
            rollSpin=Vector3.Cross(Vector3.up,rollVelocity)/Radius;
            touchDelay=1;
            StepCarry(Vector2.zero,.1f);
        }
        Roll(18,22,Vector3.right);Check(spot.x>18.4f && carryResult=="","wing");
        Roll(-18,22,Vector3.left);Check(spot.x< -18.4f && carryResult=="","other wing");
        Roll(5,30,Vector3.back);Check(spot.z<GoalZ-30.4f && carryResult=="","depth");
        Roll(0,52.5f,Vector3.back);Check(spot.z<GoalZ-52.9f && carryResult=="","midfield");
        Capture("Build/FullPitch.png");
        Roll(5,4,Vector3.forward);Check(spot.z>GoalZ-3.6f && carryResult=="","byline");
        Roll(0,.05f,Vector3.forward);Check(carryResult=="VÀO!","dribble goal");
        Roll(33.9f,19,Vector3.right);Check(carryResult=="RA NGOÀI","touchline");
        Roll(5,104.9f,Vector3.back);Check(carryResult=="RA NGOÀI","far line");
        DuelTouch(9,DuelStick,true,false);
        Check(carryResult=="" && spot.z==GoalZ-19,"restart");
        Debug.Log("PITCH LINES PASS");
    }
}
#endif
