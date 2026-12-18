#if UNITY_EDITOR
using UnityEngine;
public partial class VisionPitch {
    void CheckPossession(){
        var body=players[0];
        float worst=0,stopped=0;
        var moves=new[]{Vector2.up,Vector2.down,Vector2.left,Vector2.right,Vector2.zero,Vector2.up*.23f,Vector2.right,Vector2.down};
        foreach(int hz in new[]{30,60,120}){
            ResetDuel();
            worst=stopped=0;
            for(int i=0;i<16;i++){
                if(i%3==0)DuelTouch(9,SprintPad,true,false);
                if(i%3==2)CancelFlick(9);
                for(int frame=0;frame<hz*(i==0?1.1f:.55f);frame++){
                    StepCarry(moves[i%moves.Length],1f/hz);
                    float gap=Vector3.ProjectOnPlane(spot-body.position,Vector3.up).magnitude;
                    worst=Mathf.Max(worst,gap);
                    if(rollVelocity.sqrMagnitude<.01f)stopped=Mathf.Max(stopped,gap);
                }
            }
            Debug.Log($"POSSESSION {hz} Hz max {worst:F2} stopped {stopped:F2}");
            if(worst>1.25f || stopped>.85f)throw new System.Exception("Lost dribble");
        }
        ResetDuel();
    }
}
#endif
