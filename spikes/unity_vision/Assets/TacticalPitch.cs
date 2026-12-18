using Newtonsoft.Json.Linq;
using UnityEngine;

public partial class VisionPitch {
    // Rust draws x along the touchline and y down the board. The live 3D
    // striker always attacks +Z. Rotate around midfield at the change of ends.
    const float MidfieldZ=GoalZ-PitchLength*.5f;
    static Vector3 TacticalWorld(float x,float y,int dir,float height=0)=>
        new Vector3(dir*(y-PitchSide),height,MidfieldZ+dir*(x-PitchLength*.5f));
    static Vector2 TacticalPitch(Vector3 position,int dir)=>
        new Vector2(PitchLength*.5f+dir*(position.z-MidfieldZ),PitchSide+dir*position.x);
    static Vector3 TacticalVelocity(float vx,float vy,int dir,float vertical=0)=>
        new Vector3(dir*vy,vertical,dir*vx);
    static float TacticalYaw(float degrees,int dir)=>degrees+(dir<0?180:0);

    bool tacticalActive;
    int tacticalDirection,tacticalPlayer,tacticalDefender,tacticalGoalie;
    int tacticalMask;
    Transform tacticalRoot;
    readonly Transform[] tacticalBodies=new Transform[22];
    readonly MeshFilter[] tacticalKits=new MeshFilter[22];
    readonly Vector3[][] tacticalTracks=new Vector3[22][];
    readonly float[] tacticalPhases=new float[22];
    readonly Vector3[] tacticalStart=new Vector3[23],tacticalEnd=new Vector3[23];
    readonly float[] tacticalHead=new float[22],tacticalNextHead=new float[22];
    JToken tacticalFrom,tacticalTo;
    int tacticalSteps;

    void ReadTacticalFrame(JToken state,Vector3[] positions,float[] headings){
        var xy=state["xy"];
        var headAngles=state["head"];
        for(int i=0;i<23;i++){
            positions[i]=TacticalWorld((float)xy[i*2],(float)xy[i*2+1],tacticalDirection);
            if(i<22)headings[i]=TacticalYaw((float)headAngles[i],tacticalDirection);
        }
        positions[22].y=Mathf.Max(Radius,((float?)state["height"]??0)+Radius-.11f);
    }

    void ShowTactical(JToken from,JToken to,float t,int dir,int player,bool arrangingKickoff=false){
        if(!tacticalRoot)BuildTacticalTeam();
        bool switched=!tacticalActive || tacticalDirection!=dir || tacticalView!="tactical";
        if(!tacticalActive){
            SaveTacticalCamera();
            tacticalRoot.gameObject.SetActive(true);
            tacticalActive=true;
        }
        tacticalPlayer=player;
        tacticalDirection=dir;
        if(switched){
            tacticalView="tactical";
            SetDetailedPlayers(false);
            ApplyHighCamera();
        }
        if(to==null || (!arrangingKickoff && (bool?)to["reset"]==true))to=from;
        if(switched || tacticalFrom!=from || tacticalTo!=to){
            tacticalFrom=from;tacticalTo=to;
            tacticalMask=(int?)from["dismissedMask"]??0;
            ReadTacticalFrame(from,tacticalStart,tacticalHead);
            ReadTacticalFrame(to,tacticalEnd,tacticalNextHead);
        }
        for(int i=0;i<22;i++){
            var body=tacticalBodies[i];
            bool visible=(tacticalMask&(1<<i))==0;
            if(body.gameObject.activeSelf!=visible)body.gameObject.SetActive(visible);
            if(!visible)continue;
            var pos=Vector3.Lerp(tacticalStart[i],tacticalEnd[i],t);
            var facing=Mathf.LerpAngle(tacticalHead[i],tacticalNextHead[i],t);
            MoveTacticalBody(i,pos,facing,(tacticalEnd[i]-tacticalStart[i]).magnitude*5);
        }
        var nextBall=Vector3.Lerp(tacticalStart[22],tacticalEnd[22],t);
        var travel=nextBall-ball.position;
        if(!switched && travel.sqrMagnitude<9)
            ball.Rotate(Vector3.Cross(Vector3.up,travel)*(Mathf.Rad2Deg/Radius),Space.World);
        ball.position=nextBall;
        PositionTacticalMarks(1);
    }

    void SetDetailedPlayers(bool active){
        players[0].gameObject.SetActive(active);
        keeper.gameObject.SetActive(active);
        if(markerBones!=null)markerBones[0].gameObject.SetActive(active);
    }

    void LoadTacticalExtras(JObject snapshot){
        tacticalDirection=(int)snapshot["direction"];
        tacticalSteps=0;
        tacticalMask=0;
        foreach(var actor in snapshot["players"]){
            int slot=(int)actor["slot"];
            if((bool?)actor["active"]==false)tacticalMask|=1<<slot;
        }
        System.Array.Clear(tacticalTracks,0,tacticalTracks.Length);
        foreach(var track in snapshot["background"]){
            int slot=(int)track["slot"];
            var xy=track["xy"];
            int count=((JArray)xy).Count/2;
            var route=new Vector3[count];
            for(int i=0;i<count;i++)
                route[i]=TacticalWorld((float)xy[2*i],(float)xy[2*i+1],tacticalDirection);
            tacticalTracks[slot]=route;
        }
        UpdateTacticalExtras(0);
        PositionTacticalMarks(1);
    }

    Vector3 TacticalExtraPosition(int slot,int steps){
        var route=tacticalTracks[slot];
        if(route==null || route.Length==0)return tacticalBodies[slot].position;
        int index=Mathf.Min(steps/48,route.Length-1);
        if(index==route.Length-1)return route[index];
        return Vector3.Lerp(route[index],route[index+1],(steps%48)/48f);
    }

    void UpdateTacticalExtras(int steps){
        for(int i=0;i<22;i++){
            if(tacticalTracks[i]==null)continue;
            var pos=TacticalExtraPosition(i,steps);
            var velocity=(TacticalExtraPosition(i,steps+12)-TacticalExtraPosition(i,Mathf.Max(0,steps-12)))*10;
            float yaw=tacticalBodies[i].eulerAngles.y;
            var watch=ball.position-pos;
            float running=Mathf.InverseLerp(.2f,2f,velocity.magnitude);
            float lookAt=Mathf.Atan2(watch.x,watch.z)*Mathf.Rad2Deg;
            float travelling=Mathf.Atan2(velocity.x,velocity.z)*Mathf.Rad2Deg;
            yaw=Mathf.MoveTowardsAngle(yaw,Mathf.LerpAngle(lookAt,travelling,running),
                Mathf.Abs(steps-tacticalSteps)*StepTime*300);
            MoveTacticalBody(i,pos,yaw,velocity.magnitude);
        }
        tacticalSteps=steps;
        PositionTacticalMarks(0);
    }

    void HideTactical(){
        if(!tacticalActive)return;
        tacticalActive=false;
        tacticalRoot.gameObject.SetActive(false);
        tacticalFrom=tacticalTo=null;
        players[0].gameObject.SetActive(shooting);
        keeper.gameObject.SetActive(shooting && keeperOn);
        if(markerBones!=null)markerBones[0].gameObject.SetActive(false);
        RestoreTacticalCamera();
    }
}
