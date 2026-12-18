using UnityEngine;

public partial class VisionPitch {
    string carryResult="";
    void CheckCarryLines(ref Vector3 next){
        if(hasMarker && MarkerContact(spot,ref next,false)){
            carryResult="MẤT BÓNG";
            CancelFlick();
            return;
        }
        // Only the real lines end a dribble. A centre on the paint is still live.
        if(Mathf.Abs(next.x)>PitchSide+Radius || next.z<GoalZ-PitchLength-Radius)
            carryResult="RA NGOÀI";
        else if(next.z>GoalZ-2.2f || (momentMatch && next.z>keeperPlane-1.4f)){
            if(keeperOn){
                CaptureKeeperZones(0);
                if(ResolveKeeperContact(spot,ref next,ref rollVelocity,ref rollSpin,StepTime,out _))
                    carryResult="THỦ MÔN CẢN PHÁ";
            }
            if(carryResult==""){
                float fraction=FrameContact(spot,next,out var frame);
                if(frame!=null){
                    next=Vector3.Lerp(spot,next,fraction);
                    carryResult=MatchNotice(frame);
                }else if(next.z>=GoalZ+Radius)
                    carryResult=Mathf.Abs(next.x)+Radius<Half?"VÀO!":"RA NGOÀI";
            }
        }
        if(carryResult!="")CancelFlick();
    }
}
