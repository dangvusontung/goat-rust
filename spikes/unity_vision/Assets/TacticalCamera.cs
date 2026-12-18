using UnityEngine;

public partial class VisionPitch {
    struct TacticalEye{
        public Vector3 eye;
        public Quaternion rotation;
        public float fov;
        public TacticalEye(Camera source){
            eye=source.transform.position;
            rotation=source.transform.rotation;
            fov=source.fieldOfView;
        }
    }
    TacticalEye originalTacticalEye,highEye,shoulderEye;
    bool tacticalReturning,priorFog,priorOrthographic;
    float priorFarClip;
    Vector3 priorBallScale;
    string tacticalView;

    void SaveTacticalCamera(){
        priorFog=RenderSettings.fog;
        priorOrthographic=cam.orthographic;
        priorFarClip=cam.farClipPlane;
        originalTacticalEye=new TacticalEye(cam);
        priorBallScale=ball.localScale;
        cam.orthographic=false;
        cam.farClipPlane=240;
        RenderSettings.fog=false;
    }

    void RestoreTacticalCamera(){
        RenderSettings.fog=priorFog;
        cam.orthographic=priorOrthographic;
        cam.farClipPlane=priorFarClip;
        cam.transform.SetPositionAndRotation(originalTacticalEye.eye,originalTacticalEye.rotation);
        cam.fieldOfView=originalTacticalEye.fov;
        ball.localScale=priorBallScale;
    }

    void ApplyHighCamera(){
        // Long axis left to right on the board, even after switching ends.
        highEye.fov=40;
        highEye.rotation=Quaternion.Euler(74,-90*tacticalDirection,0);
        var centre=Vector3.forward*MidfieldZ;
        float halfExtent=Mathf.Max(39,58/Mathf.Max(.6f,cam.aspect));
        float depth=halfExtent/Mathf.Tan(highEye.fov*Mathf.Deg2Rad*.5f)+6;
        highEye.eye=centre-highEye.rotation*Vector3.forward*depth;
        cam.fieldOfView=highEye.fov;
        cam.transform.SetPositionAndRotation(highEye.eye,highEye.rotation);
        ball.localScale=priorBallScale*4.5f;
    }

    void BeginTacticalZoom(int player,int defender,int goalie,int dir){
        tacticalDirection=dir;
        tacticalPlayer=player;
        tacticalDefender=defender;
        tacticalGoalie=goalie;
        tacticalReturning=false;
        shoulderEye=new TacticalEye(cam);
        SetDetailedPlayers(true);
        tacticalBodies[player].gameObject.SetActive(false);
        tacticalBodies[defender].gameObject.SetActive(false);
        tacticalBodies[goalie].gameObject.SetActive(false);
        TacticalZoom(0);
    }

    void BeginTacticalReturn(){
        tacticalReturning=true;
        shoulderEye=new TacticalEye(cam);
        TacticalZoom(0);
    }

    void TacticalZoom(float t){
        t=Mathf.Clamp01(t);
        float high=tacticalReturning?Ease(t):1-Ease(t);
        tacticalView=t<1?(tacticalReturning?"rise":"dive"):(tacticalReturning?"handoff":"moment");
        // Move around the ball in camera space. Log-distance dolly avoids a
        // last-frame rush; interpolating the projected offset keeps the ball framed.
        var focus=ball.position;
        var a=Quaternion.Inverse(shoulderEye.rotation)*(focus-shoulderEye.eye);
        var b=Quaternion.Inverse(highEye.rotation)*(focus-highEye.eye);
        float depthA=Mathf.Max(.1f,a.z),depthB=Mathf.Max(.1f,b.z);
        var ray=Vector3.Lerp(a/depthA,b/depthB,high);
        float depth=depthA*Mathf.Pow(depthB/depthA,high);
        var shoulderAngles=shoulderEye.rotation.eulerAngles;
        var rotation=Quaternion.Euler(Mathf.LerpAngle(shoulderAngles.x,74,high),
            Mathf.LerpAngle(shoulderAngles.y,-90*tacticalDirection,high),0);
        cam.fieldOfView=Mathf.Lerp(shoulderEye.fov,highEye.fov,high);
        cam.transform.SetPositionAndRotation(focus-rotation*ray*depth,rotation);
        ball.localScale=priorBallScale*Mathf.Lerp(1,4.5f,high*high);
        PositionTacticalMarks(high);
    }
}
